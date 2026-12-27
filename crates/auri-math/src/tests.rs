use super::*;

const HALF: &str = "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>";
const QUADRATIC: &str = "<math><mi>x</mi><mo>=</mo><mfrac><mrow><mo>-</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>-</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math>";

#[tokio::test]
async fn a_formula_is_said_and_shown() {
    let math = Math::new();
    let p = Preferences::default();
    let read = math.read(HALF, &p).await.unwrap();
    assert_eq!(read.speech, "a over b");
    // Nemeth: fraction open, a, over, b, fraction closed.
    assert_eq!(read.braille, "⠹⠁⠌⠃⠼");
    let read = math.read(QUADRATIC, &p).await.unwrap();
    assert_eq!(
        read.speech,
        "x is equal to; the fraction with numerator; negative b plus or minus; the square root of b squared minus 4 a c; and denominator 2 a"
    );
    let ueb = Preferences { braille_code: "UEB".into(), ..p.clone() };
    assert_ne!(math.read(HALF, &ueb).await.unwrap().braille, "⠹⠁⠌⠃⠼");
    let german = Preferences { language: language_for("de-AT").into(), ..p.clone() };
    assert_ne!(math.read(HALF, &german).await.unwrap().speech, "a over b");
    // What is no MathML is an error, and what is asked after it is answered.
    assert!(matches!(math.read("<math><mi>a</math>", &p).await, Err(MathError::Engine(_))));
    assert_eq!(math.read(HALF, &p).await.unwrap().speech, "a over b");
}

#[tokio::test]
async fn a_formula_is_moved_in_and_its_parts_copied() {
    let math = Math::new();
    let p = Preferences::default();
    let first = math.open(HALF, &p).await.unwrap();
    assert!(first.speech.contains('a'), "{first:?}");
    // Reading another formula does not lose the place.
    math.read(QUADRATIC, &p).await.unwrap();
    let mut said = vec![first.speech];
    for command in ["ZoomIn", "MoveNext", "MoveNext", "ReadCurrent", "ZoomOutAll", "WhereAmI"] {
        said.push(math.navigate(command, &p).await.unwrap().speech);
    }
    assert!(said[2].contains("in denominator; b"), "{said:?}");
    assert!(said[3].contains("end of math"), "{said:?}");
    assert!(said[5].contains("a over b"), "{said:?}");
    assert!(math.navigate("MoveNext", &p).await.unwrap().braille.contains('⠌'));
    math.navigate("ZoomOutAll", &p).await.unwrap();
    let mathml = math.copied(CopyAs::MathMl, &p).await.unwrap();
    assert!(mathml.contains("<mfrac") && mathml.contains("<mi"), "{mathml}");
    assert_eq!(math.copied(CopyAs::Speech, &p).await.unwrap(), "a over b");
    assert_eq!(math.copied(CopyAs::Latex, &p).await.unwrap().replace(' ', ""), "\\frac{a}{b}");
    assert!(math.copied(CopyAs::AsciiMath, &p).await.unwrap().contains('/'));
}

#[test]
fn a_language_without_rules_is_said_in_english() {
    assert_eq!(language_for("tr"), "en");
    assert_eq!(language_for("de-AT"), "de");
    assert_eq!(language_for("no"), "nb");
    assert_eq!(language_for(""), "en");
}
