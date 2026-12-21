//! Backend-neutral 3D geometry data types.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Matrix4 { values: [f64; 16] }
impl Matrix4 {
    pub fn identity() -> Self { Self { values: [1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, 0.0,0.0,0.0,1.0] } }
    pub fn from_column_major(values: [f64;16]) -> Result<Self,GeometryError> {
        if values.iter().any(|v|!v.is_finite()){return Err(GeometryError::NonFinite);}
        Ok(Self{values})
    }
    pub fn translation(x:f64,y:f64,z:f64)->Result<Self,GeometryError>{
        finite(&[x,y,z])?;
        Self::from_column_major([1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, x,y,z,1.0])
    }
    pub fn scale(x:f64,y:f64,z:f64)->Result<Self,GeometryError>{
        finite(&[x,y,z])?;
        Self::from_column_major([x,0.0,0.0,0.0, 0.0,y,0.0,0.0, 0.0,0.0,z,0.0, 0.0,0.0,0.0,1.0])
    }
    pub fn perspective(fov_y:f64,aspect:f64,near:f64,far:f64)->Result<Self,GeometryError>{
        finite(&[fov_y,aspect,near,far])?;
        if fov_y<=0.0||fov_y>=std::f64::consts::PI||aspect<=0.0||near<=0.0||far<=near{return Err(GeometryError::InvalidProjection);}
        let f=1.0/(fov_y/2.0).tan();
        Self::from_column_major([f/aspect,0.0,0.0,0.0, 0.0,f,0.0,0.0, 0.0,0.0,(far+near)/(near-far),-1.0, 0.0,0.0,(2.0*far*near)/(near-far),0.0])
    }
    /// Returns self multiplied by right (column-vector convention).
    pub fn multiply(&self,right:&Self)->Self{
        let mut out=[0.0;16];
        for col in 0..4 {for row in 0..4 {for k in 0..4 {out[col*4+row]+=self.values[k*4+row]*right.values[col*4+k];}}}
        Self{values:out}
    }
    pub fn transform(&self,x:f64,y:f64,z:f64,w:f64)->Result<[f64;4],GeometryError>{
        finite(&[x,y,z,w])?;let v=[x,y,z,w];let mut out=[0.0;4];
        for row in 0..4 {for col in 0..4 {out[row]+=self.values[col*4+row]*v[col];}}
        Ok(out)
    }
    pub fn get(&self,row:usize,column:usize)->Option<f64>{if row>3||column>3{None}else{Some(self.values[column*4+row])}}
    pub fn to_array(&self)->[f64;16]{self.values}
}
fn finite(values:&[f64])->Result<(),GeometryError>{if values.iter().any(|v|!v.is_finite()){Err(GeometryError::NonFinite)}else{Ok(())}}

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Vertex{
    pub x:f64,pub y:f64,pub z:f64,pub u:f64,pub v:f64,
    pub red:f64,pub green:f64,pub blue:f64,pub alpha:f64,
    pub normal_x:f64,pub normal_y:f64,pub normal_z:f64,
}
impl Vertex{
    pub fn new(position:[f64;3],uv:[f64;2],color:[f64;4],normal:[f64;3])->Result<Self,GeometryError>{
        let values=[position[0],position[1],position[2],uv[0],uv[1],color[0],color[1],color[2],color[3],normal[0],normal[1],normal[2]];
        finite(&values)?;
        if color.iter().any(|v| !(0.0..=1.0).contains(v))||normal.iter().any(|v|v.abs()>1.0){return Err(GeometryError::InvalidVertex);}
        Ok(Self{x:position[0],y:position[1],z:position[2],u:uv[0],v:uv[1],red:color[0],green:color[1],blue:color[2],alpha:color[3],normal_x:normal[0],normal_y:normal[1],normal_z:normal[2]})
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Topology{Triangles,Lines,Points}
#[derive(Debug,Clone,PartialEq)]
pub struct Mesh{pub topology:Topology,pub vertices:Vec<Vertex>,pub indices:Vec<u32>}
impl Mesh{
    pub fn new(topology:Topology,vertices:Vec<Vertex>,indices:Vec<u32>)->Result<Self,GeometryError>{
        if vertices.is_empty()||vertices.len()>1_000_000||indices.is_empty()||indices.len()>3_000_000{return Err(GeometryError::MeshLimit);}
        let group=match topology{Topology::Triangles=>3,Topology::Lines=>2,Topology::Points=>1};
        if !indices.len().is_multiple_of(group)||indices.iter().any(|i|*i as usize>=vertices.len()){return Err(GeometryError::InvalidIndices);}
        Ok(Self{topology,vertices,indices})
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum GeometryError{NonFinite,InvalidProjection,InvalidVertex,MeshLimit,InvalidIndices}
impl fmt::Display for GeometryError{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{write!(f,"geometry error: {self:?}")}
}
impl std::error::Error for GeometryError{}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn identity_and_translation(){
        let m=Matrix4::translation(2.0,3.0,4.0).unwrap();
        assert_eq!(m.transform(1.0,1.0,1.0,1.0).unwrap(),[3.0,4.0,5.0,1.0]);
    }
    #[test] fn validates_perspective_and_indices(){
        assert!(Matrix4::perspective(1.0,1.0,0.1,100.0).is_ok());
        assert!(Matrix4::perspective(0.0,1.0,0.1,100.0).is_err());
        let v=Vertex::new([0.0;3],[0.0;2],[1.0;4],[0.0,0.0,1.0]).unwrap();
        assert!(Mesh::new(Topology::Triangles,vec![v],vec![0,1,0]).is_err());
    }
}
