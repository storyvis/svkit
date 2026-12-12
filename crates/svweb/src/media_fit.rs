//! Fit scale for the fullscreen media viewer (`media_viewer::ImageLightbox`).
//!
//! The viewer's image CSS (`max-width: 100%`, `max-height` = the stage
//! height) already shrinks a large image into the stage, and the viewer's
//! `scale()` transform multiplies that rendered size. So the fit is measured
//! against the rendered size, never the natural one: an image the CSS shrank
//! is fitted at 1.0, and only an image smaller than the stage (shown at its
//! natural size) is enlarged to fill it.

/// Ratios within this of 1.0 count as fitted: pixel rounding must not leave
/// the image a hair "zoomed in", which would arm panning.
const FITTED_TOLERANCE: f64 = 0.01;

/// The `scale()` that fits the image to the stage, in `[1.0, max_scale]`.
///
/// `natural` is the image's intrinsic size, `rendered` its CSS layout size
/// (untransformed, e.g. `clientWidth`/`clientHeight`), `stage` the box it is
/// fitted into; all in px as `(width, height)`. `None` while any size is not
/// positive (image not loaded or not laid out).
pub fn fit_scale(
    natural: (f64, f64),
    rendered: (f64, f64),
    stage: (f64, f64),
    max_scale: f64,
) -> Option<f64> {
    let sizes = [
        natural.0, natural.1, rendered.0, rendered.1, stage.0, stage.1,
    ];
    if sizes.iter().any(|v| v.is_nan() || *v <= 0.0) {
        return None;
    }
    // Half a pixel of slack: layout sizes are rounded to whole pixels.
    let css_shrunk = rendered.0 + 0.5 < natural.0 || rendered.1 + 0.5 < natural.1;
    if css_shrunk {
        return Some(1.0);
    }
    let fit = (stage.0 / rendered.0).min(stage.1 / rendered.1);
    if fit < 1.0 + FITTED_TOLERANCE {
        return Some(1.0);
    }
    Some(fit.min(max_scale.max(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: f64 = 4.0;

    /// The stage box for a viewport, per the viewer's CSS: 24 px overlay
    /// padding, `max-width: min(92vw, 1600px)`, `height: calc(100vh - 164px)`.
    fn stage_for(vw: f64, vh: f64) -> (f64, f64) {
        (
            (vw - 48.0).min(0.92 * vw).min(1600.0).floor(),
            (vh - 164.0).floor(),
        )
    }

    /// What the browser lays out for the image: shrunk (aspect kept) to fit
    /// the stage, never enlarged, rounded to whole pixels.
    fn css_fit(natural: (f64, f64), stage: (f64, f64)) -> (f64, f64) {
        let k = (stage.0 / natural.0).min(stage.1 / natural.1).min(1.0);
        ((natural.0 * k).round(), (natural.1 * k).round())
    }

    fn fit(natural: (f64, f64), vw: f64, vh: f64) -> (f64, (f64, f64), (f64, f64)) {
        let stage = stage_for(vw, vh);
        let rendered = css_fit(natural, stage);
        (
            fit_scale(natural, rendered, stage, MAX).unwrap(),
            rendered,
            stage,
        )
    }

    #[test]
    fn phone_opens_a_large_keyframe_fitted_not_tiny() {
        // The reported case: a 1376 px keyframe on a 390 px phone opened at
        // about 85 px wide, because the old fit (from the natural size) was
        // applied on top of the CSS fit.
        let (scale, rendered, stage) = fit((1376.0, 768.0), 390.0, 844.0);
        assert_eq!(scale, 1.0);
        let shown_w = rendered.0 * scale;
        assert!(
            shown_w >= 0.99 * stage.0,
            "shown {shown_w} px of a {} px stage",
            stage.0
        );
        // Portrait too.
        let (scale, rendered, stage) = fit((768.0, 1376.0), 390.0, 844.0);
        assert_eq!(scale, 1.0);
        assert!(rendered.0 >= 0.99 * stage.0 || rendered.1 >= 0.99 * stage.1);
    }

    #[test]
    fn desktop_fits_large_images_once_and_enlarges_small_ones() {
        // Larger than the stage: the CSS fitted it, so 1.0.
        let (scale, ..) = fit((4000.0, 3000.0), 1920.0, 1080.0);
        assert_eq!(scale, 1.0);
        // Smaller than the stage: enlarged until one side fills it.
        let (scale, rendered, stage) = fit((1376.0, 768.0), 1920.0, 1080.0);
        assert!((scale - stage.0 / rendered.0).abs() < 1e-9, "scale {scale}");
        assert!(scale > 1.1);
        // Tiny: capped at the viewer's maximum zoom.
        let (scale, ..) = fit((64.0, 64.0), 1920.0, 1080.0);
        assert_eq!(scale, MAX);
    }

    #[test]
    fn every_fit_stays_inside_the_stage_and_fills_it() {
        let viewports = [
            (320.0, 568.0),
            (390.0, 844.0),
            (430.0, 932.0),
            (768.0, 1024.0),
            (1366.0, 768.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
        ];
        for (vw, vh) in viewports {
            for w in (16..=6000).step_by(97) {
                for h in (16..=6000).step_by(211) {
                    let natural = (w as f64, h as f64);
                    let (scale, rendered, stage) = fit(natural, vw, vh);
                    assert!(
                        (1.0..=MAX).contains(&scale),
                        "{natural:?} @ {vw}x{vh}: {scale}"
                    );
                    let shown = (rendered.0 * scale, rendered.1 * scale);
                    assert!(
                        shown.0 <= stage.0 + 1.0 && shown.1 <= stage.1 + 1.0,
                        "{natural:?} @ {vw}x{vh} overflows: {shown:?} in {stage:?}"
                    );
                    if scale < MAX {
                        let fill = (shown.0 / stage.0).max(shown.1 / stage.1);
                        assert!(
                            fill >= 0.98,
                            "{natural:?} @ {vw}x{vh} underfills: {shown:?} in {stage:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_old_natural_size_fit_fails_the_phone_case() {
        // Mutation check: fitting from the natural size (the bug) shrinks the
        // CSS-fitted image again, which the fill property above rejects.
        let natural = (1376.0, 768.0);
        let stage = stage_for(390.0, 844.0);
        let rendered = css_fit(natural, stage);
        let buggy = (stage.0 / natural.0).min(stage.1 / natural.1).max(0.25);
        assert!(rendered.0 * buggy < 0.5 * stage.0);
        assert_eq!(fit_scale(natural, rendered, stage, MAX), Some(1.0));
    }

    #[test]
    fn rounding_near_one_does_not_arm_panning() {
        // An image a pixel narrower than the stage, shown at natural size.
        assert_eq!(
            fit_scale((341.0, 200.0), (341.0, 200.0), (342.0, 680.0), MAX),
            Some(1.0)
        );
        // A rendered size rounded half a pixel below natural is not "shrunk".
        assert_eq!(
            fit_scale((300.4, 200.0), (300.0, 200.0), (900.0, 600.0), MAX),
            Some(3.0)
        );
    }

    #[test]
    fn unloaded_or_unlaid_out_images_have_no_fit() {
        for bad in [0.0, -1.0, f64::NAN] {
            assert_eq!(
                fit_scale((bad, 10.0), (10.0, 10.0), (100.0, 100.0), MAX),
                None
            );
            assert_eq!(
                fit_scale((10.0, 10.0), (10.0, bad), (100.0, 100.0), MAX),
                None
            );
            assert_eq!(
                fit_scale((10.0, 10.0), (10.0, 10.0), (bad, 100.0), MAX),
                None
            );
        }
    }
}
