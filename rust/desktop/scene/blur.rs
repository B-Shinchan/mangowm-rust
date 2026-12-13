//! Optimized backdrop blur samples the background layer, never another client.
use smithay::backend::renderer::{
    ContextId, Renderer,
    element::Id,
    gles::{
        GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType,
        UniformValue,
    },
};
use std::cell::RefCell;

pub(crate) trait BlurRenderer: Renderer {
    fn gles(&mut self) -> &mut GlesRenderer;
    fn set_blur(frame: &mut Self::Frame<'_, '_>, blur: Option<&Blur>);
}

impl BlurRenderer for GlesRenderer {
    fn gles(&mut self) -> &mut GlesRenderer {
        self
    }
    fn set_blur(frame: &mut GlesFrame<'_, '_>, blur: Option<&Blur>) {
        apply(frame, blur);
    }
}

pub(crate) fn apply(frame: &mut GlesFrame<'_, '_>, blur: Option<&Blur>) {
    if let Some(effect) = blur {
        let [x, y, b, c, s, n] = effect.params;
        frame.override_default_tex_program(
            effect.program.clone(),
            vec![
                Uniform::new("step_uv", UniformValue::_2f(x, y)),
                Uniform::new("grading", UniformValue::_4f(b, c, s, n)),
            ],
        );
    } else {
        frame.clear_tex_program_override();
    }
}

#[derive(Debug)]
pub(crate) struct Blur {
    pub(super) id: Id,
    pub(super) program: GlesTexProgram,
    pub(super) params: [f32; 6],
}

type CachedProgram = (ContextId<GlesTexture>, Option<GlesTexProgram>);

#[derive(Default)]
pub(crate) struct Cache(RefCell<Option<CachedProgram>>);

impl Cache {
    pub(super) fn program(&self, renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
        let id = renderer.context_id();
        let mut cache = self.0.borrow_mut();
        if let Some((context, program)) = cache.as_ref()
            && context == &id
        {
            return program.clone();
        }
        let program = renderer
            .compile_custom_texture_shader(
                include_str!("blur.frag"),
                &[
                    UniformName::new("step_uv", UniformType::_2f),
                    UniformName::new("grading", UniformType::_4f),
                ],
            )
            .map_err(|error| tracing::warn!(?error, "wallpaper blur unavailable"))
            .ok();
        *cache = Some((id, program.clone()));
        program
    }
}
