//! ISO 10303-21 exchange with a closed faceted B-rep for each component.
use crate::mesh::Mesh;
use std::fmt::Arguments;
use std::io::{self, Write};

struct Exchange<W> {
    out: W,
    next: usize,
}

impl<W: Write> Exchange<W> {
    fn entity(&mut self, value: Arguments<'_>) -> io::Result<usize> {
        let id = self.next;
        self.next += 1;
        writeln!(self.out, "#{id}={value};")?;
        Ok(id)
    }

    fn solid(&mut self, mesh: &Mesh, number: usize) -> io::Result<usize> {
        let first_point = self.next;
        for &[x, y, z] in &mesh.vertices {
            // STEP requires decimal points in real-valued coordinates.
            self.entity(format_args!("CARTESIAN_POINT('',({x:.9},{y:.9},{z:.9}))"))?;
        }
        let mut faces = Vec::with_capacity(mesh.faces.len());
        for &[a, b, c] in &mesh.faces {
            let [a, b, c] = [a, b, c].map(|i| first_point + i);
            let poly = self.entity(format_args!("POLY_LOOP('',(#{a},#{b},#{c}))"))?;
            let bound = self.entity(format_args!("FACE_OUTER_BOUND('',#{poly},.T.)"))?;
            faces.push(self.entity(format_args!("FACE('',(#{bound}))"))?);
        }
        let shell = self.next;
        self.next += 1;
        write!(self.out, "#{shell}=CLOSED_SHELL('',(")?;
        for (i, face) in faces.into_iter().enumerate() {
            if i > 0 {
                write!(self.out, ",")?;
            }
            if i % 24 == 0 {
                writeln!(self.out)?;
            }
            write!(self.out, "#{face}")?;
        }
        writeln!(self.out, "));")?;
        self.entity(format_args!(
            "FACETED_BREP('PuzzleBox part {number}',#{shell})"
        ))
    }
}

pub fn write(meshes: &[Mesh], mut out: impl Write, first_part: usize) -> io::Result<()> {
    writeln!(
        out,
        "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('Faceted PuzzleBox solids'),'2;1');
FILE_NAME('PuzzleBox.step','',(''),(''),'PuzzleBox','PuzzleBox','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));
ENDSEC;
DATA;
#1=APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#2=APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#1);
#3=PRODUCT_CONTEXT('',#1,'mechanical');
#4=PRODUCT_DEFINITION_CONTEXT('part definition',#1,'design');
#5=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));
#6=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));
#7=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());
#8=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.00001),#5,'distance_accuracy_value','');
#9=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#8))GLOBAL_UNIT_ASSIGNED_CONTEXT((#5,#6,#7))REPRESENTATION_CONTEXT('','3D'));
#10=CARTESIAN_POINT('',(0.,0.,0.));
#11=DIRECTION('',(0.,0.,1.));
#12=DIRECTION('',(1.,0.,0.));
#13=AXIS2_PLACEMENT_3D('',#10,#11,#12);"
    )?;
    let mut file = Exchange { out, next: 14 };
    for (i, mesh) in meshes.iter().enumerate() {
        let number = first_part + i;
        let solid = file.solid(&mesh.compact_for_cad(), number)?;
        let product = file.entity(format_args!(
            "PRODUCT('PB-{number}','PuzzleBox part {number}','',(#3))"
        ))?;
        let form = file.entity(format_args!(
            "PRODUCT_DEFINITION_FORMATION('','',#{product})"
        ))?;
        let definition = file.entity(format_args!("PRODUCT_DEFINITION('design','',#{form},#4)"))?;
        let shape = file.entity(format_args!(
            "PRODUCT_DEFINITION_SHAPE('','',#{definition})"
        ))?;
        let representation = file.entity(format_args!(
            "FACETED_BREP_SHAPE_REPRESENTATION('PuzzleBox part {number}',(#13,#{solid}),#9)"
        ))?;
        file.entity(format_args!(
            "SHAPE_DEFINITION_REPRESENTATION(#{shape},#{representation})"
        ))?;
    }
    writeln!(file.out, "ENDSEC;\nEND-ISO-10303-21;")?;
    file.out.flush()
}
