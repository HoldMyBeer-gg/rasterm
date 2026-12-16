/// Depth buffer for Z-buffering: how far away the nearest thing drawn at each
/// pixel is, or infinity where nothing has been drawn
pub struct DepthBuffer {
    width: usize,
    height: usize,
    buffer: Vec<f32>,
}

impl DepthBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            buffer: vec![f32::INFINITY; width * height],
        }
    }

    #[inline(always)]
    pub fn get(&self, x: usize, y: usize) -> f32 {
        debug_assert!(x < self.width && y < self.height);
        unsafe { *self.buffer.get_unchecked(y * self.width + x) }
    }

    #[inline(always)]
    pub fn set(&mut self, x: usize, y: usize, depth: f32) {
        debug_assert!(x < self.width && y < self.height);
        unsafe {
            *self.buffer.get_unchecked_mut(y * self.width + x) = depth;
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub(crate) fn data_mut(&mut self) -> &mut [f32] {
        &mut self.buffer
    }

    pub fn clear(&mut self) {
        self.buffer.fill(f32::INFINITY);
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.buffer.resize(width * height, f32::INFINITY);
        }
    }
}
