//! Deterministic viewport fitting, continuous zoom and clamped panning.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub zoom: Option<f32>,
    pub pan: [f32; 2],
}
impl Default for Geometry {
    fn default() -> Self {
        Self {
            zoom: None,
            pan: [0.; 2],
        }
    }
}
impl Geometry {
    pub fn scale(self, image: [f32; 2], area: [f32; 2]) -> f32 {
        self.zoom
            .unwrap_or_else(|| (area[0] / image[0]).min(area[1] / image[1]))
            .clamp(0.01, 16.)
    }
    pub fn zoom_by(&mut self, by: f32, image: [f32; 2], area: [f32; 2]) {
        let old = self.scale(image, area);
        let new = (old * by).clamp(0.01, 16.);
        self.zoom = Some(new);
        for p in &mut self.pan {
            *p *= new / old;
        }
        self.clamp(image, area);
    }
    pub fn clamp(&mut self, image: [f32; 2], area: [f32; 2]) {
        let scale = self.scale(image, area);
        for i in 0..2 {
            let limit = ((image[i] * scale - area[i]) / 2.).max(0.);
            self.pan[i] = self.pan[i].clamp(-limit, limit);
        }
    }
    pub fn rect(mut self, image: [f32; 2], area: [f32; 2]) -> [f32; 4] {
        self.clamp(image, area);
        let scale = self.scale(image, area);
        let [w, h] = image.map(|v| v * scale);
        [
            (area[0] - w) / 2. + self.pan[0],
            (area[1] - h) / 2. + self.pan[1],
            w,
            h,
        ]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_zoom_pan() {
        let mut g = Geometry::default();
        assert_eq!(g.rect([1000., 500.], [500., 500.]), [0., 125., 500., 250.]);
        g.zoom_by(4., [1000., 500.], [500., 500.]);
        g.pan = [9999., -9999.];
        g.clamp([1000., 500.], [500., 500.]);
        assert_eq!(g.pan, [750., -250.]);
    }
}
