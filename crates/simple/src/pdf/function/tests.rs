use super::*;

fn postscript(code: &[u8], input: &[f32], outputs: usize) -> Vec<f32> {
    let mut lexer = Lexer::new(code);
    lexer.token();
    let function = Function::PostScript {
        domain: vec![[0.0, 1.0]; input.len()],
        range: vec![[-100.0, 100.0]; outputs],
        program: program(&mut lexer, 0).unwrap(),
    };
    function.eval(input)
}

#[test]
fn postscript_runs_arithmetic_and_stack_operators() {
    assert_eq!(
        postscript(b"{ dup 2 mul exch 1 add }", &[0.5], 2),
        [1.0, 1.5]
    );
    assert_eq!(
        postscript(b"{ 1 2 3 3 1 roll }", &[0.0], 3),
        [3.0, 1.0, 2.0]
    );
    assert_eq!(
        postscript(
            b"{ 4 -1 bitshift 1 40 bitshift 1 -2147483648 bitshift }",
            &[0.0],
            3
        ),
        [2.0, 0.0, 0.0]
    );
}

#[test]
fn postscript_branches_on_ifelse() {
    assert_eq!(
        postscript(b"{ 0.5 gt { 1 } { 0 } ifelse }", &[0.75], 1),
        [1.0]
    );
    assert_eq!(
        postscript(b"{ 0.5 gt { 1 } { 0 } ifelse }", &[0.25], 1),
        [0.0]
    );
}

#[test]
fn postscript_survives_an_empty_stack() {
    assert_eq!(
        postscript(b"{ pop pop add exch roll copy index }", &[0.5], 1),
        [0.0]
    );
}

#[test]
fn functions_shared_down_a_long_chain_stop_at_the_node_budget() {
    let mut pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
    for number in 10..50 {
        let next = number + 1;
        pdf.extend_from_slice(
            format!("{number} 0 obj [{next} 0 R {next} 0 R] endobj\n").as_bytes(),
        );
    }
    pdf.extend_from_slice(
        b"50 0 obj << /FunctionType 2 /Domain [0 1] /N 1 >> endobj\ntrailer << /Root 1 0 R >>",
    );
    let file = File::open(&pdf, "").unwrap();
    assert!(Function::parse(&file, &Object::Ref(10, 0), 0).is_none());
    assert!(Function::parse(&file, &Object::Ref(45, 0), 0).is_some());
}

#[test]
fn exponential_interpolates_between_c0_and_c1() {
    let function = Function::Exponential {
        domain: [0.0, 1.0],
        c0: vec![0.0, 1.0],
        c1: vec![1.0, 0.0],
        exponent: 1.0,
    };
    assert_eq!(function.eval(&[0.25]), [0.25, 0.75]);
}

#[test]
fn stitching_picks_the_function_of_its_bound() {
    let half = |c0: f32, c1: f32| Function::Exponential {
        domain: [0.0, 1.0],
        c0: vec![c0],
        c1: vec![c1],
        exponent: 1.0,
    };
    let function = Function::Stitching {
        domain: [0.0, 1.0],
        functions: vec![half(0.0, 1.0), half(1.0, 0.0)],
        bounds: vec![0.5],
        encode: vec![[0.0, 1.0], [0.0, 1.0]],
    };
    assert_eq!(function.eval(&[0.25]), [0.5]);
    assert_eq!(function.eval(&[0.75]), [0.5]);
}

#[test]
fn sampled_interpolates_between_samples() {
    let function = Function::Sampled {
        domain: vec![[0.0, 1.0]],
        range: vec![[0.0, 1.0]],
        size: vec![2],
        encode: vec![[0.0, 1.0]],
        decode: vec![[0.0, 1.0]],
        samples: vec![0.0, 1.0],
    };
    assert_eq!(function.eval(&[0.5]), [0.5]);
}
