use super::{detect_content_bounds, frame, BoundsTracker, ContentBounds, Rgba, RgbaImage};

#[test]
fn black_bars_are_symmetric_and_temporally_stable() {
    let mut image = RgbaImage::from_pixel(160, 100, Rgba([0, 0, 0, 255]));
    for y in 12..88 {
        for x in 0..160 {
            image.put_pixel(x, y, Rgba([180, 40, 20, 255]));
        }
    }
    let image = frame(image);
    let crop = detect_content_bounds(&image);
    assert_eq!((crop.top, crop.bottom), (12, 88));
    let full = ContentBounds::full(&image);
    let mut tracker = BoundsTracker::new(full);
    assert_eq!(tracker.update(crop), full);
    assert_eq!(tracker.update(crop), full);
    assert_eq!(tracker.update(crop), crop);
    assert_eq!(tracker.update(full), crop);
}

#[test]
fn crop_change_requires_consecutive_confirmations() {
    let full = ContentBounds {
        left: 0,
        top: 0,
        right: 160,
        bottom: 100,
    };
    let first = ContentBounds {
        top: 12,
        bottom: 88,
        ..full
    };
    let next = ContentBounds {
        top: 20,
        bottom: 80,
        ..full
    };
    let mut tracker = BoundsTracker::new(full);
    for _ in 0..3 {
        tracker.update(first);
    }
    assert_eq!(tracker.update(next), first);
    assert_eq!(tracker.update(next), first);
    assert_eq!(tracker.update(full), first);
    assert_eq!(tracker.update(next), first);
    assert_eq!(tracker.update(next), first);
    assert_eq!(tracker.update(next), next);
    for _ in 0..11 {
        assert_eq!(tracker.update(full), next);
    }
    assert_eq!(tracker.update(full), full);
}

#[test]
fn bars_do_not_trim_content_between_coarse_scan_steps() {
    let image = frame(RgbaImage::from_fn(160, 100, |_, y| {
        Rgba(if (13..87).contains(&y) {
            [180, 40, 20, 255]
        } else {
            [0, 0, 0, 255]
        })
    }));
    let crop = detect_content_bounds(&image);
    assert_eq!((crop.top, crop.bottom), (13, 87));
}

#[test]
fn a_single_dark_edge_is_not_a_pair_of_black_bars() {
    let image = frame(RgbaImage::from_fn(160, 360, |_, y| {
        Rgba(if y < 3 {
            [0, 0, 0, 255]
        } else {
            [100, 100, 100, 255]
        })
    }));
    assert_eq!(detect_content_bounds(&image), ContentBounds::full(&image));
}

#[test]
fn percentile_includes_content_at_the_far_end_of_a_scanline() {
    let image = frame(RgbaImage::from_fn(160, 100, |x, y| {
        let value = if (12..88).contains(&y) {
            100
        } else if x >= 150 {
            24
        } else {
            0
        };
        Rgba([value, value, value, 255])
    }));
    assert_eq!(detect_content_bounds(&image), ContentBounds::full(&image));
}
