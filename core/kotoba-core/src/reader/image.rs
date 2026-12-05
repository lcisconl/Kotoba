//! Image-source overlays: one translucent tappable polygon per recognised word, coloured by its
//! look. Port of the Expo app's `src/features/image/ImageAnalysisView.tsx` (overlay list) with the
//! server's box computation (`AnalysisService.AttachBoxes`) as a fallback for tokens that arrive
//! without `boxes`.

use crate::model::{Analysis, AnalyzedToken, JlptLevel, OcrLine, Point, Quad};

use super::look::{TokenLook, token_key, token_look};

/// Overlay of one token on the source image. Quads are in image pixels (the UI scales the
/// image-sized coordinate space to the displayed size).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderOverlay {
    /// Token key (`"start:end"`), the same key the text view uses.
    pub token_key: String,
    pub sentence_index: u32,
    /// Fill style; `Plain` tokens are drawn (nearly) transparent but stay tappable.
    pub look: TokenLook,
    /// One quad per OCR line the token touches.
    pub quads: Vec<Quad>,
}

/// The photo layer of an image source.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderImageLayer {
    /// Image size in pixels (the overlay coordinate space).
    pub width: i32,
    pub height: i32,
    pub overlays: Vec<ReaderOverlay>,
}

/// Builds the overlay layer, or `None` when the analysis has no usable image metadata.
pub fn image_layer(analysis: &Analysis, my_level: Option<JlptLevel>) -> Option<ReaderImageLayer> {
    let image = analysis.image.as_ref()?;
    if image.width <= 0 || image.height <= 0 {
        return None;
    }
    let mut overlays = Vec::new();
    for (si, sentence) in analysis.sentences.iter().enumerate() {
        for token in &sentence.tokens {
            if !token.clickable {
                continue;
            }
            let quads = token_quads(analysis, token);
            if quads.is_empty() {
                continue;
            }
            overlays.push(ReaderOverlay {
                token_key: token_key(token),
                sentence_index: u32::try_from(si).unwrap_or(u32::MAX),
                look: token_look(token, my_level),
                quads,
            });
        }
    }
    Some(ReaderImageLayer { width: image.width, height: image.height, overlays })
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    Point { x: round1(a.x + (b.x - a.x) * t), y: round1(a.y + (b.y - a.y) * t) }
}

/// The part of a line quad covering characters `[a, b)` (fractions of the line), split along
/// its long axis (top to bottom for vertical lines, left to right otherwise).
fn sub_quad(line: &OcrLine, a: f64, b: f64) -> Quad {
    let q = &line.quad;
    if line.vertical {
        Quad {
            top_left: lerp(q.top_left, q.bottom_left, a),
            top_right: lerp(q.top_right, q.bottom_right, a),
            bottom_right: lerp(q.top_right, q.bottom_right, b),
            bottom_left: lerp(q.top_left, q.bottom_left, b),
        }
    } else {
        Quad {
            top_left: lerp(q.top_left, q.top_right, a),
            top_right: lerp(q.top_left, q.top_right, b),
            bottom_right: lerp(q.bottom_left, q.bottom_right, b),
            bottom_left: lerp(q.bottom_left, q.bottom_right, a),
        }
    }
}

/// Quads of the OCR lines covering `[start, end)`.
pub(crate) fn boxes_for(lines: &[OcrLine], start: u32, end: u32) -> Vec<Quad> {
    lines
        .iter()
        .filter(|l| end > l.start && start < l.end)
        .map(|l| {
            let len = f64::from(l.end.saturating_sub(l.start).max(1));
            let a = (f64::from(start.max(l.start) - l.start) / len).clamp(0.0, 1.0);
            let b = (f64::from(end.min(l.end).saturating_sub(l.start)) / len).clamp(0.0, 1.0);
            sub_quad(l, a, b)
        })
        .collect()
}

/// Token boxes as stored, or computed from the OCR lines.
pub(crate) fn token_quads(analysis: &Analysis, token: &AnalyzedToken) -> Vec<Quad> {
    match (&token.boxes, &analysis.image) {
        (Some(b), _) => b.clone(),
        (None, Some(img)) => boxes_for(&img.lines, token.start, token.end),
        (None, None) => Vec::new(),
    }
}
