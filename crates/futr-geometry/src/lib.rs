//! Platform-neutral geometry primitives ported from FUTR's legacy engine.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f64; 3],
    pub uv: [f64; 2],
    /// Linear RGBA components in the inclusive range 0..=1.
    pub color: [f64; 4],
    pub normal: [f64; 3],
}

impl Vertex {
    pub fn new(position: [f64; 3], uv: [f64; 2], color: [f64; 4], normal: [f64; 3]) -> Result<Self, GeometryError> {
        if position.into_iter().chain(uv).chain(color).chain(normal).any(|v| !v.is_finite()) {
            return Err(GeometryError::NonFinite);
        }
        if color.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(GeometryError::ColorOutOfRange);
        }
        if normal.iter().any(|v| !(-1.0..=1.0).contains(v)) {
            return Err(GeometryError::NormalOutOfRange);
        }
        Ok(Self { position, uv, color, normal })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology { Triangles, Lines, Points }

#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub topology: Topology,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub const MAX_VERTICES: usize = 1_000_000;
    pub const MAX_INDICES: usize = 3_000_000;

    pub fn new(topology: Topology, vertices: Vec<Vertex>, indices: Vec<u32>) -> Result<Self, GeometryError> {
        if vertices.is_empty() { return Err(GeometryError::EmptyVertices); }
        if vertices.len() > Self::MAX_VERTICES || indices.len() > Self::MAX_INDICES {
            return Err(GeometryError::MeshTooLarge);
        }
        if indices.is_empty() { return Err(GeometryError::EmptyIndices); }
        let group = match topology { Topology::Triangles => 3, Topology::Lines => 2, Topology::Points => 1 };
        if indices.len() % group != 0 { return Err(GeometryError::InvalidTopologyCount); }
        if indices.iter().any(|&i| i as usize >= vertices.len()) { return Err(GeometryError::IndexOutOfRange); }
        Ok(Self { topology, vertices, indices })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Matrix4 { values: [f64; 16] }

impl Matrix4 {
    pub fn identity() -> Self {
        Self { values: [1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, 0.0,0.0,0.0,1.0] }
    }
    /// Constructs a column-major matrix, matching OpenGL conventions.
    pub fn from_column_major(values: [f64; 16]) -> Result<Self, GeometryError> {
        if values.iter().any(|v| !v.is_finite()) { return Err(GeometryError::NonFinite); }
        Ok(Self { values })
    }
    pub fn translation(x: f64, y: f64, z: f64) -> Result<Self, GeometryError> {
        finite_all([x,y,z])?;
        Self::from_column_major([1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, x,y,z,1.0])
    }
    pub fn scale(x: f64, y: f64, z: f64) -> Result<Self, GeometryError> {
        finite_all([x,y,z])?;
        Self::from_column_major([x,0.0,0.0,0.0, 0.0,y,0.0,0.0, 0.0,0.0,z,0.0, 0.0,0.0,0.0,1.0])
    }
    pub fn perspective(fov_y: f64, aspect: f64, near: f64, far: f64) -> Result<Self, GeometryError> {
        finite_all([fov_y,aspect,near,far])?;
        if fov_y <= 0.0 || fov_y >= std::f64::consts::PI || aspect <= 0.0 || near <= 0.0 || far <= near {
            return Err(GeometryError::InvalidProjection);
        }
        let f = 1.0 / (fov_y / 2.0).tan();
        Self::from_column_major([f/aspect,0.0,0.0,0.0, 0.0,f,0.0,0.0, 0.0,0.0,(far+near)/(near-far),-1.0, 0.0,0.0,(2.0*far*near)/(near-far),0.0])
    }
    /// Returns self multiplied by right.
    pub fn multiply(&self, right: &Self) -> Self {
        let mut out = [0.0; 16];
        for col in 0..4 { for row in 0..4 {
            for k in 0..4 { out[col*4+row] += self.values[k*4+row] * right.values[col*4+k]; }
        }}
        Self { values: out }
    }
    pub fn transform(&self, vector: [f64; 4]) -> Result<[f64; 4], GeometryError> {
        finite_all(vector)?;
        let mut out = [0.0; 4];
        for row in 0..4 { for col in 0..4 { out[row] += self.values[col*4+row] * vector[col]; }}
        Ok(out)
    }
    pub fn get(&self, row: usize, column: usize) -> Option<f64> {
        (row < 4 && column < 4).then(|| self.values[column*4+row])
    }
    pub fn as_column_major(&self) -> &[f64; 16] { &self.values }
}

fn finite_all<const N: usize>(values: [f64; N]) -> Result<(), GeometryError> {
    if values.iter().all(|v| v.is_finite()) { Ok(()) } else { Err(GeometryError::NonFinite) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryError {
    NonFinite, ColorOutOfRange, NormalOutOfRange, EmptyVertices, EmptyIndices,
    MeshTooLarge, InvalidTopologyCount, IndexOutOfRange, InvalidProjection,
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for GeometryError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex() -> Vertex {
        Vertex::new([0.0;3], [0.0;2], [1.0;4], [0.0,0.0,1.0]).unwrap()
    }

    #[test]
    fn validates_vertex_color_and_normal_ranges() {
        assert!(Vertex::new([0.0;3], [0.0;2], [1.1,0.0,0.0,1.0], [0.0;3]).is_err());
        assert!(Vertex::new([0.0;3], [0.0;2], [1.0;4], [0.0,0.0,1.1]).is_err());
    }

    #[test]
    fn validates_mesh_topology_and_indices() {
        assert!(Mesh::new(Topology::Triangles, vec![vertex();3], vec![0,1]).is_err());
        assert!(Mesh::new(Topology::Lines, vec![vertex();2], vec![0,2]).is_err());
        assert!(Mesh::new(Topology::Triangles, vec![vertex();3], vec![0,1,2]).is_ok());
    }

    #[test]
    fn matrix_uses_column_major_transform_and_multiplication() {
        let translation = Matrix4::translation(2.0,3.0,4.0).unwrap();
        assert_eq!(translation.transform([1.0,1.0,1.0,1.0]).unwrap(), [3.0,4.0,5.0,1.0]);
        assert_eq!(Matrix4::identity().multiply(&translation), translation);
    }

    #[test]
    fn rejects_invalid_projection_and_non_finite_values() {
        assert_eq!(Matrix4::perspective(1.0,1.0,1.0,1.0).unwrap_err(), GeometryError::InvalidProjection);
        assert_eq!(Matrix4::from_column_major([f64::NAN;16]).unwrap_err(), GeometryError::NonFinite);
    }
}
