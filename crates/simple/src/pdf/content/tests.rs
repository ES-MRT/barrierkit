use super::*;

#[test]
fn operators_carry_their_operands() {
    let operations: Vec<Operation> =
        Operations::new(b"1 0 0 RG /F1 12 Tf [(a) -20 (b)] TJ").collect();
    assert_eq!(operations.len(), 3);
    let Operation::Operator(operator, operands) = &operations[1] else {
        panic!()
    };
    assert_eq!(*operator, b"Tf");
    assert_eq!(operands.len(), 2);
}

#[test]
fn an_inline_image_is_read_by_its_length_and_expanded() {
    let operations: Vec<Operation> =
        Operations::new(b"BI /W 2 /H 1 /CS /RGB /BPC 8 ID \x00EI\x01\x02\x03 EI Q").collect();
    let Operation::InlineImage(dict, data) = &operations[0] else {
        panic!()
    };
    assert_eq!(data.len(), 6);
    assert!(dict.get(&b"ColorSpace"[..]).unwrap().is_name(b"DeviceRGB"));
    assert_eq!(operations[1], Operation::Operator(b"Q", vec![]));
}

#[test]
fn a_filtered_inline_image_ends_at_a_free_standing_ei() {
    let operations: Vec<Operation> = Operations::new(b"BI /F /AHx ID 00ff> EI Q").collect();
    let Operation::InlineImage(_, data) = &operations[0] else {
        panic!()
    };
    assert_eq!(*data, b"00ff>");
}

#[test]
fn an_inline_image_whose_size_wraps_ends_at_ei() {
    let operations: Vec<Operation> =
        Operations::new(b"BI /W 4294967295 /H 4294967297 /CS /G /BPC 8 ID EI Q").collect();
    assert_eq!(operations.len(), 2);
    assert_eq!(operations[1], Operation::Operator(b"Q", vec![]));
}

#[test]
fn garbage_ends_without_looping() {
    let garbage: Vec<u8> = (0..2000u32).map(|index| (index * 31 % 256) as u8).collect();
    assert!(Operations::new(&garbage).count() < 4000);
}
