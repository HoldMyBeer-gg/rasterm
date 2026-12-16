use std::ops::{Deref, DerefMut};

/// The most numbers a vertex can carry: a position, a normal, texture
/// coordinates, and four to spare.
pub const MAX_ATTRIBUTES: usize = 12;

/// A vertex's numbers, kept in place. One of these is made for every pixel
/// drawn, so it must never need memory from the heap. Reads as a slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attributes {
    values: [f32; MAX_ATTRIBUTES],
    len: usize,
}

impl Attributes {
    /// `len` zeros.
    ///
    /// # Panics
    /// If `len` is over [`MAX_ATTRIBUTES`].
    pub fn zeros(len: usize) -> Self {
        assert!(
            len <= MAX_ATTRIBUTES,
            "a vertex carries at most {MAX_ATTRIBUTES} numbers, not {len}"
        );
        Self {
            values: [0.0; MAX_ATTRIBUTES],
            len,
        }
    }
}

impl Deref for Attributes {
    type Target = [f32];
    #[inline(always)]
    fn deref(&self) -> &[f32] {
        &self.values[..self.len]
    }
}

impl DerefMut for Attributes {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [f32] {
        &mut self.values[..self.len]
    }
}

impl From<&[f32]> for Attributes {
    fn from(values: &[f32]) -> Self {
        let mut out = Self::zeros(values.len());
        out.copy_from_slice(values);
        out
    }
}

impl From<Vec<f32>> for Attributes {
    fn from(values: Vec<f32>) -> Self {
        Self::from(values.as_slice())
    }
}

/// Vertex data structure with arbitrary attributes
#[derive(Clone, Debug)]
pub struct Vertex {
    /// Vertex attributes (position, normal, uv, etc.)
    pub data: Attributes,
}

impl Vertex {
    /// # Panics
    /// If `size` is over [`MAX_ATTRIBUTES`].
    pub fn new(size: usize) -> Self {
        Self {
            data: Attributes::zeros(size),
        }
    }

    /// # Panics
    /// If there are more than [`MAX_ATTRIBUTES`] numbers.
    pub fn from_data(data: impl Into<Attributes>) -> Self {
        Self { data: data.into() }
    }

    /// Perspective-correct varying interpolation
    #[inline]
    pub fn correct(&self, w: f32) -> Self {
        let mut out = self.clone();
        for v in out.data.iter_mut() {
            *v /= w;
        }
        out
    }

    /// Interpolate three vertices with barycentric weights
    #[inline]
    pub fn interpolate(
        v0: &Self,
        v1: &Self,
        v2: &Self,
        w0: f32,
        w1: f32,
        w2: f32,
        depth: f32,
    ) -> Self {
        let mut out = Self::new(v0.len());
        // Vertices of one triangle carry the same numbers. All of the array
        // is worked through, since a fixed length is what makes it quick.
        for (i, v) in out.data.values.iter_mut().enumerate() {
            *v = (v0.data.values[i] * w0 + v1.data.values[i] * w1 + v2.data.values[i] * w2) * depth;
        }
        out
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_back_what_went_in() {
        let v = Vertex::from_data(vec![1.0, 2.0, 3.0]);
        assert_eq!(v.len(), 3);
        assert_eq!(&v.data[..], [1.0, 2.0, 3.0]);
        assert!(Vertex::new(0).is_empty());
        assert_eq!(Vertex::new(MAX_ATTRIBUTES).len(), MAX_ATTRIBUTES);
    }

    #[test]
    #[should_panic(expected = "at most 12 numbers, not 13")]
    fn too_many_numbers_are_refused() {
        Vertex::from_data(vec![0.0; MAX_ATTRIBUTES + 1]);
    }

    #[test]
    fn it_blends_by_weight() {
        let [a, b, c] = [1.0, 2.0, 4.0].map(|v| Vertex::from_data(vec![v, -v]));
        let mid = Vertex::interpolate(&a, &b, &c, 0.5, 0.25, 0.25, 2.0);
        assert_eq!(&mid.data[..], [4.0, -4.0]);
    }
}
