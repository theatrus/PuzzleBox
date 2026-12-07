use std::borrow::Cow;
use std::io::{self, Write};

pub type Vertex = [f32; 3];

#[derive(Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub faces: Vec<[usize; 3]>,
}

impl Mesh {
    /// Connect two counterclockwise rings with outward-facing triangles.
    pub fn connect(&mut self, a: usize, b: usize, count: usize) {
        for i in 0..count {
            let j = (i + 1) % count;
            self.faces
                .extend([[a + i, a + j, b + j], [a + i, b + j, b + i]]);
        }
    }

    pub fn disk(&mut self, ring: usize, count: usize, center: Vertex, up: bool) {
        self.fan_faces(ring, count, center, up);
    }

    fn fan_faces(&mut self, ring: usize, count: usize, center: Vertex, up: bool) {
        let c = self.vertices.len();
        self.vertices.push(center);
        self.faces
            .extend((0..count).map(|i| Self::fan_face(ring, count, c, up, i)));
    }

    fn fan_face(ring: usize, count: usize, c: usize, up: bool, i: usize) -> [usize; 3] {
        let j = (i + 1) % count;
        if up {
            [c, ring + i, ring + j]
        } else {
            [c, ring + j, ring + i]
        }
    }

    /// STEP importers reconstruct a full B-rep, including an edge record for
    /// every facet boundary. Simplify the CAD copy within a small absolute
    /// quadric error and check that every edge is still used in both directions.
    pub fn compact_for_cad(&self) -> Cow<'_, Self> {
        if self.faces.len() <= 8_000 {
            return Cow::Borrowed(self);
        }
        for tolerance in [0.065, 0.045, 0.025] {
            if let Ok(mesh) = self.simplify(tolerance) {
                return Cow::Owned(mesh);
            }
        }
        eprintln!("Retaining full STEP detail to preserve a closed shell.");
        Cow::Borrowed(self)
    }

    fn simplify(&self, tolerance: f32) -> io::Result<Self> {
        use rmeshopt::{SIMPLIFY_ERROR_ABSOLUTE, SIMPLIFY_PRESERVE_FOLDS, simplify};
        let indices: Vec<u32> = self.faces.iter().flatten().map(|&i| i as u32).collect();
        let mut simplified = vec![0; indices.len()];
        let len = simplify(
            &mut simplified,
            &indices,
            self.vertices.as_flattened(),
            self.vertices.len(),
            size_of::<Vertex>(),
            24_000,
            tolerance,
            SIMPLIFY_ERROR_ABSOLUTE | SIMPLIFY_PRESERVE_FOLDS,
            None,
        );
        if len == 0 {
            return Err(io::Error::other("STEP simplification produced no faces"));
        }
        // Collapsing a thin wedge can leave two coincident, opposite faces.
        // Remove these pairs before checking the remaining shell.
        let mut remaining = std::collections::HashMap::new();
        let triangles = simplified[..len].as_chunks::<3>().0;
        for (i, &[a, b, c]) in triangles.iter().enumerate() {
            let mut key = [a, b, c];
            key.sort_unstable();
            let forwards = (a < b) ^ (b < c) ^ (a < c);
            if remaining.remove(&(key, !forwards)).is_none()
                && remaining.insert((key, forwards), i).is_some()
            {
                return Err(io::Error::other(
                    "STEP simplification produced duplicate faces",
                ));
            }
        }
        let mut retained: Vec<_> = remaining.into_values().collect();
        retained.sort_unstable();
        let mut mesh = Self::default();
        let mut remap = vec![usize::MAX; self.vertices.len()];
        let mut edges = std::collections::HashSet::with_capacity(len);
        for index in retained {
            let tri = &triangles[index];
            let mut face = [0; 3];
            for (i, &vertex) in tri.iter().enumerate() {
                let v = vertex as usize;
                if remap[v] == usize::MAX {
                    remap[v] = mesh.vertices.len();
                    mesh.vertices.push(self.vertices[v]);
                }
                face[i] = remap[v];
            }
            let normal = triangle_normal(face.map(|i| mesh.vertices[i]));
            if normal == [0.0; 3] {
                return Err(io::Error::other(
                    "STEP simplification produced a collapsed face",
                ));
            }
            let [a, b, c] = face;
            for edge in [(a, b), (b, c), (c, a)] {
                if edge.0 == edge.1 || !edges.insert(edge) {
                    return Err(io::Error::other(
                        "STEP simplification produced a non-manifold edge",
                    ));
                }
            }
            mesh.faces.push(face);
        }
        if mesh.faces.is_empty() || edges.iter().any(|&(a, b)| !edges.contains(&(b, a))) {
            return Err(io::Error::other(
                "STEP simplification produced an open edge",
            ));
        }
        Ok(mesh)
    }

    pub fn write_stl(meshes: &[Self], mut out: impl Write) -> io::Result<()> {
        let mut header = [0; 80];
        header[..9].copy_from_slice(b"PuzzleBox");
        out.write_all(&header)?;
        let count = meshes
            .iter()
            .map(|mesh| mesh.faces.len() as u32)
            .sum::<u32>();
        out.write_all(&count.to_le_bytes())?;
        for mesh in meshes {
            for face in &mesh.faces {
                let [a, b, c] = face.map(|i| mesh.vertices[i]);
                let normal = triangle_normal([a, b, c]);
                let length = normal[0].hypot(normal[1]).hypot(normal[2]);
                for value in normal
                    .map(|value| value / length)
                    .into_iter()
                    .chain(a)
                    .chain(b)
                    .chain(c)
                {
                    out.write_all(&value.to_le_bytes())?;
                }
                out.write_all(&[0, 0])?;
            }
        }
        out.flush()
    }
}

fn triangle_normal([a, b, c]: [Vertex; 3]) -> Vertex {
    let u: Vertex = std::array::from_fn(|i| b[i] - a[i]);
    let v: Vertex = std::array::from_fn(|i| c[i] - a[i]);
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}
