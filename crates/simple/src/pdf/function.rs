use crate::pdf::file::File;
use crate::pdf::filter::decode;
use crate::pdf::lexer::{Lexer, Token};
use crate::pdf::limits::{MAX_CALCULATOR, MAX_FUNCTION_NODES, MAX_FUNCTION_SAMPLES, MAX_NESTING};
use crate::pdf::object::{Dict, Object};

const MAX_STACK: usize = 100;
const MAX_STEPS: usize = 10_000;

/// A PDF function (§7.10): sampled, exponential, stitching, PostScript calculator, or an array of one-output
/// functions.
#[derive(Debug)]
pub(crate) enum Function {
    Sampled {
        domain: Vec<[f32; 2]>,
        range: Vec<[f32; 2]>,
        size: Vec<usize>,
        encode: Vec<[f32; 2]>,
        decode: Vec<[f32; 2]>,
        samples: Vec<f32>,
    },
    Exponential {
        domain: [f32; 2],
        c0: Vec<f32>,
        c1: Vec<f32>,
        exponent: f32,
    },
    Stitching {
        domain: [f32; 2],
        functions: Vec<Function>,
        bounds: Vec<f32>,
        encode: Vec<[f32; 2]>,
    },
    PostScript {
        domain: Vec<[f32; 2]>,
        range: Vec<[f32; 2]>,
        program: Vec<Code>,
    },
    Many(Vec<Function>),
}

#[derive(Debug)]
pub(crate) enum Code {
    Number(f32),
    Operator(Box<[u8]>),
    Block(Vec<Code>),
}

fn pairs(file: &File, dict: &Dict, key: &[u8]) -> Option<Vec<[f32; 2]>> {
    Some(file.floats(dict, key)?.as_chunks::<2>().0.to_vec())
}

// `f32::clamp` panics on an inverted interval, and a file can write one.
fn intervals(file: &File, dict: &Dict, key: &[u8]) -> Option<Vec<[f32; 2]>> {
    Some(
        pairs(file, dict, key)?
            .iter()
            .map(|[low, high]| [low.min(*high), low.max(*high)])
            .collect(),
    )
}

impl Function {
    pub fn parse(file: &File, object: &Object, depth: usize) -> Option<Self> {
        let mut nodes = MAX_FUNCTION_NODES;
        Self::parse_counted(file, object, depth, &mut nodes)
    }

    // Shared objects make a tree of 64 levels hold 2^64 nodes, so the depth limit alone does not bound the work.
    fn parse_counted(
        file: &File,
        object: &Object,
        depth: usize,
        nodes: &mut usize,
    ) -> Option<Self> {
        if depth > MAX_NESTING || *nodes == 0 {
            return None;
        }
        *nodes -= 1;
        let object = file.resolve(object);
        if let Some(items) = object.array() {
            let functions: Option<Vec<Function>> = items
                .iter()
                .map(|item| Self::parse_counted(file, item, depth + 1, nodes))
                .collect();
            return Some(Self::Many(functions?));
        }
        let dict = object.dict()?;
        let domain = intervals(file, dict, b"Domain").filter(|domain| !domain.is_empty())?;
        match file.get(dict, b"FunctionType")?.int()? {
            0 => Self::sampled(file, &object, domain),
            2 => Some(Self::Exponential {
                domain: domain[0],
                c0: file.floats(dict, b"C0").unwrap_or_else(|| vec![0.0]),
                c1: file.floats(dict, b"C1").unwrap_or_else(|| vec![1.0]),
                exponent: file.get(dict, b"N")?.float()?,
            }),
            3 => {
                let functions: Option<Vec<Function>> = file
                    .get(dict, b"Functions")?
                    .array()?
                    .iter()
                    .map(|item| Self::parse_counted(file, item, depth + 1, nodes))
                    .collect();
                let functions = functions?;
                let bounds = file.floats(dict, b"Bounds").unwrap_or_default();
                let encode = pairs(file, dict, b"Encode").unwrap_or_default();
                (bounds.len() + 1 == functions.len() && encode.len() == functions.len()).then_some(
                    Self::Stitching {
                        domain: domain[0],
                        functions,
                        bounds,
                        encode,
                    },
                )
            }
            4 => {
                let stream = object.stream()?;
                let code = decode(&stream.dict, &stream.data, Some(file)).ok()?;
                if code.len() > MAX_CALCULATOR {
                    return None;
                }
                let mut lexer = Lexer::new(&code);
                let Some(Token::Keyword(b"{")) = lexer.token() else {
                    return None;
                };
                Some(Self::PostScript {
                    domain,
                    range: intervals(file, dict, b"Range")?,
                    program: program(&mut lexer, 0)?,
                })
            }
            _ => None,
        }
    }

    fn sampled(file: &File, object: &Object, domain: Vec<[f32; 2]>) -> Option<Self> {
        let stream = object.stream()?;
        let dict = &stream.dict;
        let range = intervals(file, dict, b"Range")?;
        let size: Vec<usize> = file
            .floats(dict, b"Size")?
            .iter()
            .map(|size| size.max(1.0) as usize)
            .collect();
        if size.len() != domain.len() || range.is_empty() {
            return None;
        }
        let bits = file.get(dict, b"BitsPerSample")?.int()?;
        if ![1, 2, 4, 8, 12, 16, 24, 32].contains(&bits) {
            return None;
        }
        let count = size
            .iter()
            .try_fold(range.len(), |total, size| total.checked_mul(*size))
            .filter(|count| *count <= MAX_FUNCTION_SAMPLES)?;
        let data = decode(dict, &stream.data, Some(file)).ok()?;
        let max = ((1u64 << bits) - 1) as f32;
        let samples = (0..count)
            .map(|index| read_bits(&data, index, bits as usize) as f32 / max)
            .collect();
        let encode = pairs(file, dict, b"Encode")
            .unwrap_or_else(|| size.iter().map(|size| [0.0, (*size - 1) as f32]).collect());
        let decode = pairs(file, dict, b"Decode").unwrap_or_else(|| range.clone());
        Some(Self::Sampled {
            domain,
            range,
            size,
            encode,
            decode,
            samples,
        })
    }

    pub fn eval(&self, input: &[f32]) -> Vec<f32> {
        let first = input.first().copied().unwrap_or(0.0);
        match self {
            Self::Many(functions) => functions
                .iter()
                .flat_map(|function| function.eval(input))
                .collect(),
            Self::Exponential {
                domain,
                c0,
                c1,
                exponent,
            } => {
                let x = first.clamp(domain[0], domain[1]).powf(*exponent);
                c0.iter().zip(c1).map(|(a, b)| a + x * (b - a)).collect()
            }
            Self::Stitching {
                domain,
                functions,
                bounds,
                encode,
            } => {
                let x = first.clamp(domain[0], domain[1]);
                let index = bounds
                    .iter()
                    .take_while(|bound| x >= **bound)
                    .count()
                    .min(functions.len() - 1);
                let low = if index == 0 {
                    domain[0]
                } else {
                    bounds[index - 1]
                };
                let high = bounds.get(index).copied().unwrap_or(domain[1]);
                let [e0, e1] = encode[index];
                functions[index].eval(&[interpolate(x, low, high, e0, e1)])
            }
            Self::Sampled {
                domain,
                range,
                size,
                encode,
                decode,
                samples,
            } => sample(input, domain, range, size, encode, decode, samples),
            Self::PostScript {
                domain,
                range,
                program,
            } => {
                let mut stack: Vec<f32> = input
                    .iter()
                    .zip(domain)
                    .map(|(value, [low, high])| value.clamp(*low, *high))
                    .collect();
                let mut steps = 0;
                run(program, &mut stack, &mut steps);
                let start = stack.len().saturating_sub(range.len());
                range
                    .iter()
                    .enumerate()
                    .map(|(index, [low, high])| {
                        stack
                            .get(start + index)
                            .copied()
                            .unwrap_or(0.0)
                            .clamp(*low, *high)
                    })
                    .collect()
            }
        }
    }
}

fn interpolate(x: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> f32 {
    if (x1 - x0).abs() < f32::EPSILON {
        y0
    } else {
        y0 + (x - x0) * (y1 - y0) / (x1 - x0)
    }
}

fn read_bits(data: &[u8], index: usize, bits: usize) -> u64 {
    let start = index * bits;
    (0..bits).fold(0u64, |value, bit| {
        let at = start + bit;
        let set = data
            .get(at / 8)
            .is_some_and(|byte| byte >> (7 - at % 8) & 1 == 1);
        value << 1 | u64::from(set)
    })
}

// shortcut: linear between samples along the first input only, the nearest sample along the others; enough for
// colour transforms, upgrade to multilinear if a sampled shading shows banding.
fn sample(
    input: &[f32],
    domain: &[[f32; 2]],
    range: &[[f32; 2]],
    size: &[usize],
    encode: &[[f32; 2]],
    decode: &[[f32; 2]],
    samples: &[f32],
) -> Vec<f32> {
    let outputs = range.len();
    let mut base = 0usize;
    let mut stride = outputs;
    let mut fraction = 0.0;
    let mut next = 0usize;
    for (dimension, size) in size.iter().enumerate() {
        let [low, high] = domain.get(dimension).copied().unwrap_or([0.0, 1.0]);
        let [e0, e1] = encode
            .get(dimension)
            .copied()
            .unwrap_or([0.0, (*size - 1) as f32]);
        let x = input
            .get(dimension)
            .copied()
            .unwrap_or(0.0)
            .clamp(low, high);
        let position = interpolate(x, low, high, e0, e1).clamp(0.0, (*size - 1) as f32);
        let index = position.floor() as usize;
        if dimension == 0 {
            fraction = position - index as f32;
            next = if index + 1 < *size { stride } else { 0 };
            base += index * stride;
        } else {
            base += position.round() as usize * stride;
        }
        stride *= size;
    }
    (0..outputs)
        .map(|output| {
            let a = samples.get(base + output).copied().unwrap_or(0.0);
            let b = samples.get(base + next + output).copied().unwrap_or(a);
            let value = a + (b - a) * fraction;
            let [d0, d1] = decode.get(output).copied().unwrap_or([0.0, 1.0]);
            let [r0, r1] = range[output];
            (d0 + value * (d1 - d0)).clamp(r0.min(r1), r0.max(r1))
        })
        .collect()
}

fn program(lexer: &mut Lexer, depth: usize) -> Option<Vec<Code>> {
    if depth > MAX_NESTING {
        return None;
    }
    let mut code = Vec::new();
    loop {
        match lexer.token()? {
            Token::Keyword(b"}") => return Some(code),
            Token::Keyword(b"{") => code.push(Code::Block(program(lexer, depth + 1)?)),
            Token::Keyword(word) => code.push(Code::Operator(Box::from(word))),
            Token::Object(Object::Bool(value)) => {
                code.push(Code::Number(f32::from(u8::from(value))))
            }
            Token::Object(number) => code.push(Code::Number(number.float()?)),
            _ => return None,
        }
    }
}

fn run(program: &[Code], stack: &mut Vec<f32>, steps: &mut usize) {
    let mut index = 0;
    while let Some(code) = program.get(index) {
        index += 1;
        *steps += 1;
        if *steps > MAX_STEPS || stack.len() > MAX_STACK {
            return;
        }
        match code {
            Code::Number(value) => stack.push(*value),
            Code::Block(_) => {}
            Code::Operator(word) => match &word[..] {
                b"if" => {
                    if let (Some(Code::Block(body)), Some(condition)) =
                        (program.get(index.wrapping_sub(2)), stack.pop())
                        && condition != 0.0
                    {
                        run(body, stack, steps);
                    }
                }
                b"ifelse" => {
                    let blocks = (
                        program.get(index.wrapping_sub(3)),
                        program.get(index.wrapping_sub(2)),
                    );
                    if let ((Some(Code::Block(yes)), Some(Code::Block(no))), Some(condition)) =
                        (blocks, stack.pop())
                    {
                        run(if condition != 0.0 { yes } else { no }, stack, steps);
                    }
                }
                operator => operate(operator, stack),
            },
        }
    }
}

fn operate(operator: &[u8], stack: &mut Vec<f32>) {
    let truth = |value: bool| f32::from(u8::from(value));
    let unary = |stack: &mut Vec<f32>, apply: fn(f32) -> f32| {
        if let Some(value) = stack.pop() {
            stack.push(apply(value));
        }
    };
    let binary = |stack: &mut Vec<f32>, apply: &dyn Fn(f32, f32) -> f32| {
        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
            stack.push(apply(a, b));
        }
    };
    match operator {
        b"abs" => unary(stack, f32::abs),
        b"neg" => unary(stack, |value| -value),
        b"ceiling" => unary(stack, f32::ceil),
        b"floor" => unary(stack, f32::floor),
        b"round" => unary(stack, f32::round),
        b"truncate" | b"cvi" => unary(stack, f32::trunc),
        b"cvr" => {}
        b"sqrt" => unary(stack, |value| value.max(0.0).sqrt()),
        b"sin" => unary(stack, |value| value.to_radians().sin()),
        b"cos" => unary(stack, |value| value.to_radians().cos()),
        b"ln" => unary(stack, f32::ln),
        b"log" => unary(stack, f32::log10),
        b"not" => unary(stack, |value| {
            if value == 0.0 {
                1.0
            } else if value == 1.0 {
                0.0
            } else {
                !(value as i32) as f32
            }
        }),
        b"add" => binary(stack, &|a, b| a + b),
        b"sub" => binary(stack, &|a, b| a - b),
        b"mul" => binary(stack, &|a, b| a * b),
        b"div" => binary(stack, &|a, b| if b == 0.0 { 0.0 } else { a / b }),
        b"idiv" => binary(stack, &|a, b| {
            if b as i32 == 0 {
                0.0
            } else {
                (a as i32).wrapping_div(b as i32) as f32
            }
        }),
        b"mod" => binary(stack, &|a, b| {
            if b as i32 == 0 {
                0.0
            } else {
                (a as i32).wrapping_rem(b as i32) as f32
            }
        }),
        b"exp" => binary(stack, &f32::powf),
        b"atan" => binary(stack, &|a, b| a.atan2(b).to_degrees().rem_euclid(360.0)),
        b"eq" => binary(stack, &|a, b| truth(a == b)),
        b"ne" => binary(stack, &|a, b| truth(a != b)),
        b"gt" => binary(stack, &|a, b| truth(a > b)),
        b"ge" => binary(stack, &|a, b| truth(a >= b)),
        b"lt" => binary(stack, &|a, b| truth(a < b)),
        b"le" => binary(stack, &|a, b| truth(a <= b)),
        b"and" => binary(stack, &|a, b| (a as i32 & b as i32) as f32),
        b"or" => binary(stack, &|a, b| (a as i32 | b as i32) as f32),
        b"xor" => binary(stack, &|a, b| (a as i32 ^ b as i32) as f32),
        b"bitshift" => binary(stack, &|a, b| {
            let (value, shift) = (a as i32, b as i32);
            let shifted = match shift >= 0 {
                true => value.checked_shl(shift.unsigned_abs()),
                false => value.checked_shr(shift.unsigned_abs()),
            };
            shifted.unwrap_or(0) as f32
        }),
        b"true" => stack.push(1.0),
        b"false" => stack.push(0.0),
        b"pop" => {
            stack.pop();
        }
        b"dup" => {
            if let Some(top) = stack.last() {
                stack.push(*top);
            }
        }
        b"exch" => {
            let length = stack.len();
            if length >= 2 {
                stack.swap(length - 1, length - 2);
            }
        }
        b"copy" => {
            let count = stack.pop().unwrap_or(0.0).max(0.0) as usize;
            if count <= stack.len() && stack.len() + count <= MAX_STACK {
                let start = stack.len() - count;
                stack.extend_from_within(start..);
            }
        }
        b"index" => {
            let offset = stack.pop().unwrap_or(0.0).max(0.0) as usize;
            if offset < stack.len() {
                stack.push(stack[stack.len() - 1 - offset]);
            }
        }
        b"roll" => {
            let (Some(shift), Some(count)) = (stack.pop(), stack.pop()) else {
                return;
            };
            let count = count.max(0.0) as usize;
            if count > 0 && count <= stack.len() {
                let start = stack.len() - count;
                let shift = (shift as i64).rem_euclid(count as i64) as usize;
                stack[start..].rotate_right(shift);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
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
}
