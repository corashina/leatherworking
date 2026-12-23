//! The letters of the stamps as simple lines. A letter is 4 wide and 6 high.

use bevy::math::Vec2;

const HEIGHT_MM: f32 = 5.0;

/// The lines of one letter in mm. The centre of the letter is 0,0.
pub fn strokes(letter: char) -> Vec<Vec<Vec2>> {
    // Two digits are one point: x, then y.
    let (plain, accent) = plain(letter);
    let text = match plain {
        'A' => "002640 1232",
        'B' => "00063645443303 3342413000",
        'C' => "4536160501103041",
        'D' => "00062644422000",
        'E' => "46060040 0333",
        'F' => "460600 0333",
        'G' => "45361605011030414323",
        'H' => "0006 4046 0343",
        'I' => "2026",
        'J' => "4641301001",
        'K' => "0006 460340",
        'L' => "060040",
        'M' => "0006224640",
        'N' => "00064046",
        'O' => "100105163645413010",
        'P' => "00063645443303",
        'Q' => "100105163645413010 2240",
        'R' => "00063645443303 2340",
        'S' => "453616050413334241301001",
        'T' => "0646 2620",
        'U' => "060110304146",
        'V' => "062046",
        'W' => "0610243046",
        'X' => "0046 0640",
        'Y' => "062346 2320",
        'Z' => "06460040",
        // The place of a letter that comes later.
        ' ' => "",
        // A letter that these stamps do not have.
        _ => "0006464000",
    };
    let size = HEIGHT_MM / 6.0;
    let point =
        |p: &[u8; 2]| Vec2::new(f32::from(p[0] - b'0') - 2.0, f32::from(p[1] - b'0') - 3.0) * size;
    let line = |s: &str| s.as_bytes().as_chunks::<2>().0.iter().map(point).collect();
    let accent = if accent { "1737" } else { "" };
    text.split(' ').chain([accent]).filter(|s| !s.is_empty()).map(line).collect()
}

fn plain(letter: char) -> (char, bool) {
    let plain = match letter {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' | 'Ø' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' => 'Y',
        _ => return (letter, false),
    };
    (plain, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_letter_has_lines_in_its_box() {
        for letter in ('A'..='Z').chain("ÑÉß".chars()) {
            let lines = strokes(letter);
            assert!(!lines.is_empty());
            for line in lines {
                assert!(line.len() > 1, "{letter}");
                assert!(line.iter().all(|p| p.x.abs() < 1.8 && p.y.abs() < 3.5), "{letter}");
            }
        }
    }
}
