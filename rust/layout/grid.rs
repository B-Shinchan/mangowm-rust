use smithay::utils::{Logical, Rectangle, Size};

use super::inner_gap;

#[derive(Clone, Copy)]
struct Track {
    start: f32,
    length: f32,
}

pub(super) fn grid(
    size: Size<i32, Logical>,
    area: Rectangle<i32, Logical>,
    count: usize,
    inner_main: i32,
    inner_cross: i32,
    ratios: Option<&super::resize::Ratios>,
) -> Vec<Rectangle<i32, Logical>> {
    if count == 1 {
        let width = ((area.size.w as f32 * 0.9) as i32).max(1);
        let height = ((area.size.h as f32 * 0.9) as i32).max(1);
        return vec![rect(
            size,
            Track {
                start: ((size.w - width) / 2) as f32,
                length: width as f32,
            },
            Track {
                start: ((size.h - height) / 2) as f32,
                length: height as f32,
            },
        )];
    }
    if count == 2 {
        let columns = tracks(
            area.loc.x,
            area.size.w,
            count,
            inner_main,
            ratios.map(|r| r.columns.as_slice()),
        );
        let height = ((f64::from(area.size.h) * 0.65) as i32).max(1);
        let row = Track {
            start: ((size.h - height) / 2 + area.loc.y) as f32,
            length: height as f32,
        };
        return columns
            .into_iter()
            .map(|col| rect(size, col, row))
            .collect();
    }

    let column_count = square_columns(count);
    let row_count = count.div_ceil(column_count);
    let columns = tracks(
        area.loc.x,
        area.size.w,
        column_count,
        inner_main,
        ratios.map(|r| r.columns.as_slice()),
    );
    let rows = tracks(
        area.loc.y,
        area.size.h,
        row_count,
        inner_cross,
        ratios.map(|r| r.rows.as_slice()),
    );
    let remainder = count % column_count;
    let short_row = if remainder == 0 {
        Vec::new()
    } else {
        let gap = inner_gap(area.size.w, column_count, inner_main) as f32;
        // Center the occupied tracks without discarding their individual proportions.
        let mut short = columns[..remainder].to_vec();
        let occupied = short.iter().map(|t| t.length).sum::<f32>() + (remainder - 1) as f32 * gap;
        let offset = (size.w as f32 - occupied) * 0.5 - area.loc.x as f32;
        for track in &mut short {
            track.start += offset;
        }
        short
    };

    let mut tiles = Vec::with_capacity(count);
    for (index, row) in rows.into_iter().enumerate() {
        let columns = if index == row_count - 1 && remainder != 0 {
            &short_row
        } else {
            &columns
        };
        tiles.extend(columns.iter().map(|&column| rect(size, column, row)));
    }
    tiles
}

pub(super) fn fair(
    size: Size<i32, Logical>,
    area: Rectangle<i32, Logical>,
    count: usize,
    inner_main: i32,
    inner_cross: i32,
    ratios: Option<&super::resize::Ratios>,
) -> Vec<Rectangle<i32, Logical>> {
    let column_count = square_columns(count);
    let short_count = count / column_count;
    let remainder = count % column_count;
    let short_columns = column_count - remainder;
    let columns = tracks(
        area.loc.x,
        area.size.w,
        column_count,
        inner_main,
        ratios.map(|r| r.columns.as_slice()),
    );
    let short_rows = tracks(
        area.loc.y,
        area.size.h,
        short_count,
        inner_cross,
        ratios.map(|r| r.rows.as_slice()),
    );
    let tall_rows = if remainder == 0 {
        Vec::new()
    } else {
        tracks(
            area.loc.y,
            area.size.h,
            short_count + 1,
            inner_cross,
            ratios.map(|r| r.rows.as_slice()),
        )
    };

    // Distribute the extra windows to the final columns in column-major order.
    let mut tiles = Vec::with_capacity(count);
    for (index, column) in columns.into_iter().enumerate() {
        let rows = if index < short_columns {
            &short_rows
        } else {
            &tall_rows
        };
        tiles.extend(rows.iter().map(|&row| rect(size, column, row)));
    }
    tiles
}

pub(super) fn square_columns(count: usize) -> usize {
    let square_root = count.isqrt();
    square_root + usize::from(square_root * square_root < count)
}

fn tracks(
    origin: i32,
    length: i32,
    count: usize,
    max_gap: i32,
    weights: Option<&[f32]>,
) -> Vec<Track> {
    let gap = inner_gap(length, count, max_gap);
    let available = (i64::from(length) - (count - 1) as i64 * i64::from(gap)) as f32;
    let weight = |i| weights.and_then(|w| w.get(i)).copied().unwrap_or(1.0f32);
    let sum: f32 = (0..count).map(weight).sum();
    let end = (origin + length) as f32;
    let mut start = origin as f32;
    (0..count)
        .map(|index| {
            let length = if index == count - 1 {
                end - start
            } else {
                available * (weight(index) / sum)
            };
            let track = Track { start, length };
            start += length + gap as f32;
            track
        })
        .collect()
}

fn rect(size: Size<i32, Logical>, column: Track, row: Track) -> Rectangle<i32, Logical> {
    // Keep usable rectangles when there are more cells than logical pixels.
    let x = (column.start as i32).clamp(0, size.w - 1);
    let y = (row.start as i32).clamp(0, size.h - 1);
    let width = (column.length as i32).clamp(1, size.w - x);
    let height = (row.length as i32).clamp(1, size.h - y);
    Rectangle::new((x, y).into(), (width, height).into())
}
