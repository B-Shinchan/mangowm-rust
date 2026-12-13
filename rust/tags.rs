use crate::common::types::{MAX_TAGS, tag_mask};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TagSet(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagScope {
    Active,
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TagDirection {
    Previous,
    Next,
}

impl TagSet {
    pub(crate) const FIRST: Self = Self(1);

    pub(crate) fn single(index: usize) -> Self {
        assert!(index < MAX_TAGS);
        Self(1 << index)
    }

    pub(crate) const fn first(self) -> usize {
        self.0.trailing_zeros() as usize
    }

    pub(crate) const fn bits(self) -> u32 {
        self.0
    }

    pub(crate) fn from_bits(bits: u32) -> Option<Self> {
        let masked = bits & tag_mask(MAX_TAGS as u32);
        (masked != 0).then_some(Self(masked))
    }

    pub(crate) fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) fn numbers(self) -> impl Iterator<Item = usize> {
        (0..MAX_TAGS)
            .filter(move |&index| self.intersects(Self::single(index)))
            .map(|index| index + 1)
    }

    pub(crate) fn parse(numbers: &str) -> Option<Self> {
        let mut mask = 0;
        for number in numbers.split('|') {
            let number = number.trim().parse::<usize>().ok()?;
            if !(1..=MAX_TAGS).contains(&number) {
                return None;
            }
            mask |= Self::single(number - 1).0;
        }
        Some(Self(mask))
    }

    pub(crate) fn within(self, count: usize) -> bool {
        self.0 & !tag_mask(count.min(MAX_TAGS) as u32) == 0
    }

    pub(crate) fn restrict(self, count: usize) -> Self {
        let count = count.clamp(1, MAX_TAGS);
        let remaining = self.0 & tag_mask(count as u32);
        if remaining == 0 {
            Self::single(count - 1)
        } else {
            Self(remaining)
        }
    }

    pub(crate) fn shift(
        self,
        direction: TagDirection,
        count: usize,
        last: usize,
        wrap: bool,
    ) -> Option<Self> {
        if count == 0 || last == 0 {
            return None;
        }
        let count = count.min(MAX_TAGS);
        let last = last.min(count);
        let valid_mask = tag_mask(count as u32);
        let active = self.0 & valid_mask;
        if active == 0 {
            return None;
        }
        let active_first = active.trailing_zeros() as usize;
        let mask = match direction {
            TagDirection::Previous if wrap && active == 1 => 1u32 << (last - 1),
            TagDirection::Previous => active >> 1,
            TagDirection::Next if wrap && active_first + 1 >= last => 1,
            TagDirection::Next => active << 1,
        } & valid_mask;
        (mask != 0 && mask != active).then_some(Self(mask))
    }

    pub(crate) fn all(count: usize) -> Self {
        Self(tag_mask(count.clamp(1, MAX_TAGS) as u32))
    }

    pub(crate) fn is_single(self) -> bool {
        self.0.count_ones() == 1
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) fn difference(self, other: Self) -> Option<Self> {
        let mask = self.0 & !other.0;
        (mask != 0).then_some(Self(mask))
    }

    pub(crate) fn remap(self, map: &[usize; MAX_TAGS]) -> Self {
        let mut mask = 0u32;
        for (src_idx, &dst_num) in map.iter().enumerate() {
            if self.intersects(Self::single(src_idx)) {
                // Match C `tag_remap_mask` (`arrange.c:1261-1271`): unmapped slots preserve source bits.
                let target_idx = if (1..=MAX_TAGS).contains(&dst_num) {
                    dst_num - 1
                } else {
                    src_idx
                };
                mask |= Self::single(target_idx).0;
            }
        }
        if mask == 0 { self } else { Self(mask) }
    }

    pub(crate) fn toggle(self, other: Self) -> Self {
        let mask = self.0 ^ other.0;
        if mask == 0 { self } else { Self(mask) }
    }
}

#[cfg(test)]
mod tests {
    use super::{TagDirection, TagSet};

    #[test]
    fn toggling_matches_windows_on_any_visible_tag() {
        let first = TagSet::FIRST;
        let third = TagSet::single(2);
        let view = first.toggle(third);

        assert_eq!(view.first(), 0);
        assert!(view.intersects(first));
        assert!(view.intersects(third));
        assert!(!view.intersects(TagSet::single(1)));
        assert_eq!(view.toggle(first), third);
        assert_eq!(view.toggle(first).first(), 2);
    }

    #[test]
    fn the_final_active_tag_cannot_be_removed() {
        let tag = TagSet::single(8);
        assert_eq!(tag.toggle(tag), tag);
    }

    #[test]
    fn numbered_tags_use_all_31_bits_below_the_scratchpad_bit() {
        let tags = TagSet::parse("1|16|31").unwrap();
        assert!(tags.within(31));
        assert!(!tags.within(30));
        assert_eq!(tags.numbers().collect::<Vec<_>>(), [1, 16, 31]);
        assert!(TagSet::parse("0").is_none());
        assert!(TagSet::parse("32").is_none());
    }

    #[test]
    fn shifting_preserves_multi_tag_views_and_wraps_at_the_configured_limit() {
        let view = TagSet::parse("2|4").unwrap();
        assert_eq!(
            view.shift(TagDirection::Previous, 5, 5, false),
            TagSet::parse("1|3")
        );
        assert_eq!(
            view.shift(TagDirection::Next, 5, 5, false),
            TagSet::parse("3|5")
        );
        let highest = TagSet::single(30);
        assert_eq!(highest.shift(TagDirection::Next, 31, 31, false), None);
        assert_eq!(
            highest.shift(TagDirection::Next, 31, 31, true),
            Some(TagSet::FIRST)
        );
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, 31, 31, true),
            Some(highest)
        );
    }

    #[test]
    fn masking_empty_masks_and_parse_reject_invalid_inputs_like_c() {
        use crate::common::types::{MAX_TAGS, TAG0_MASK};

        assert_eq!(TagSet::from_bits(0), None);
        assert_eq!(TagSet::from_bits(TAG0_MASK), None);
        assert_eq!(TagSet::from_bits(u32::MAX), Some(TagSet::all(MAX_TAGS)));

        let low_and_high = TagSet::from_bits(TAG0_MASK | 1 | (1 << 30)).unwrap();
        assert_eq!(low_and_high.bits(), 1 | (1 << 30));
        assert_eq!(low_and_high.numbers().collect::<Vec<_>>(), [1, 31]);
        assert_eq!(low_and_high.first(), 0);
        assert!(!low_and_high.is_single());

        let single_last = TagSet::single(MAX_TAGS - 1);
        assert!(single_last.is_single());
        assert_eq!(single_last.first(), MAX_TAGS - 1);
        assert_eq!(single_last.difference(single_last), None);
        assert_eq!(
            low_and_high.difference(TagSet::FIRST),
            Some(TagSet::single(30))
        );
        assert_eq!(
            TagSet::FIRST.union(TagSet::single(30)),
            TagSet::from_bits(1 | (1 << 30)).unwrap()
        );

        assert_eq!(TagSet::parse(" 2 | 1 | 2 | 31 "), TagSet::parse("1|2|31"));
        for invalid in [
            "", "   ", "|", "0", "32", "-1", "1|", "|2", "1||2", "1|0", "1|32", "abc",
        ] {
            assert_eq!(
                TagSet::parse(invalid),
                None,
                "expected None for {invalid:?}"
            );
        }
    }

    #[test]
    fn all_supported_tag_counts_and_count_changes_handle_boundaries_cleanly() {
        use crate::common::types::MAX_TAGS;

        assert!(!TagSet::FIRST.within(0));
        assert_eq!(TagSet::all(0), TagSet::FIRST);
        assert_eq!(TagSet::all(MAX_TAGS + 5), TagSet::all(MAX_TAGS));
        assert_eq!(TagSet::FIRST.restrict(0), TagSet::FIRST);
        assert_eq!(TagSet::single(30).restrict(0), TagSet::FIRST);
        assert!(TagSet::single(30).within(1usize << 32));
        assert_eq!(
            TagSet::single(30).restrict(1usize << 32),
            TagSet::single(30)
        );

        for count in 1..=MAX_TAGS {
            let all = TagSet::all(count);
            assert_eq!(all.numbers().count(), count);
            assert!(all.within(count));
            assert_eq!(all.restrict(count), all);

            let last = TagSet::single(count - 1);
            assert!(last.within(count));
            if count > 1 {
                assert!(!last.within(count - 1));
                assert_eq!(last.restrict(count - 1), TagSet::single(count - 2));
                assert_eq!(TagSet::FIRST.union(last).restrict(count - 1), TagSet::FIRST);
            }
        }
    }

    #[test]
    fn wrapping_and_invalid_shifts_preserve_tag_bounds() {
        use crate::common::types::MAX_TAGS;

        // Every supported count 1..=31 wraps and stops accurately at both boundaries.
        for count in 1..=MAX_TAGS {
            let first = TagSet::FIRST;
            let last = TagSet::single(count - 1);
            assert_eq!(
                first.shift(TagDirection::Previous, count, count, false),
                None
            );
            assert_eq!(last.shift(TagDirection::Next, count, count, false), None);

            if count == 1 {
                assert_eq!(first.shift(TagDirection::Previous, 1, 1, true), None);
                assert_eq!(first.shift(TagDirection::Next, 1, 1, true), None);
            } else {
                assert_eq!(
                    first.shift(TagDirection::Previous, count, count, true),
                    Some(last)
                );
                assert_eq!(
                    last.shift(TagDirection::Next, count, count, true),
                    Some(first)
                );
                assert_eq!(
                    first.shift(TagDirection::Next, count, count, false),
                    Some(TagSet::single(1))
                );
                assert_eq!(
                    last.shift(TagDirection::Previous, count, count, false),
                    Some(TagSet::single(count - 2))
                );
            }
        }

        // tag_gather (`last < count`): `wrap = true` wraps at `last`, `wrap = false` advances up to `count`.
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, 9, 3, true),
            Some(TagSet::single(2))
        );
        assert_eq!(
            TagSet::single(2).shift(TagDirection::Next, 9, 3, true),
            Some(TagSet::FIRST)
        );
        assert_eq!(
            TagSet::single(2).shift(TagDirection::Next, 9, 3, false),
            Some(TagSet::single(3))
        );

        // Multi-tag view boundary clipping & non-wrapping left shift when lowest bit > 1 vs == 1.
        let low_high = TagSet::parse("1|5").unwrap();
        assert_eq!(
            low_high.shift(TagDirection::Previous, 5, 5, true),
            TagSet::parse("4")
        );
        assert_eq!(
            low_high.shift(TagDirection::Next, 5, 5, false),
            TagSet::parse("2")
        );
        assert_eq!(
            TagSet::parse("3|5")
                .unwrap()
                .shift(TagDirection::Next, 5, 5, true),
            TagSet::parse("4")
        );

        // Invalid counts, shift bounds, and out-of-range TagSets must never panic or leak bits > count.
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, 0, 0, true),
            None
        );
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, 5, 0, true),
            None
        );
        assert_eq!(
            TagSet::single(1).shift(TagDirection::Previous, 0, 0, false),
            None
        );
        assert_eq!(TagSet::FIRST.shift(TagDirection::Next, 0, 0, true), None);
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, 5, 9, true),
            Some(TagSet::single(4))
        );
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, MAX_TAGS, MAX_TAGS + 1, true),
            Some(TagSet::single(MAX_TAGS - 1))
        );
        assert_eq!(
            TagSet::FIRST.shift(TagDirection::Previous, MAX_TAGS, MAX_TAGS + 2, true),
            Some(TagSet::single(MAX_TAGS - 1))
        );
        assert_eq!(
            TagSet::single(1).shift(TagDirection::Next, 1usize << 32, MAX_TAGS, false),
            Some(TagSet::single(2))
        );
        // Tag outside `count = 4` must not shift down into `1..=4`.
        assert_eq!(
            TagSet::single(4).shift(TagDirection::Previous, 4, 4, false),
            None
        );
        assert_eq!(
            TagSet::parse("1|5")
                .unwrap()
                .shift(TagDirection::Previous, 4, 4, false),
            None
        );
    }

    #[test]
    fn remap_preserves_unmapped_bits_in_multitag_masks_like_c() {
        use crate::common::types::MAX_TAGS;

        let mut map = [0usize; MAX_TAGS];
        map[2] = 2; // tag 3 -> tag 2; tag 5 (index 4) stays unmapped (0).

        let only_unmapped = TagSet::single(4).remap(&map);
        assert_eq!(only_unmapped, TagSet::single(4));

        // C `tag_remap_mask` (`arrange.c:1261-1271`) keeps unmapped bits per-tag.
        let mixed = TagSet::parse("3|5").unwrap().remap(&map);
        assert_eq!(mixed, TagSet::parse("2|5").unwrap());
    }
}
