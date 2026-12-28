//! Which form of a text a language has for a number, as the header of its
//! catalog says it: `nplurals=2; plural=(n != 1);`, an expression of C.

/// The forms of a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plurals {
    pub forms: usize,
    rule: Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Rule {
    Number,
    Value(u64),
    Two(Operator, Box<(Rule, Rule)>),
    Choice(Box<(Rule, Rule, Rule)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Or,
    And,
    Equal,
    Unequal,
    LessOrEqual,
    MoreOrEqual,
    Less,
    More,
    Remainder,
}

/// The operators, those that bind least first.
const OPERATORS: [&[(&str, Operator)]; 5] = [
    &[("||", Operator::Or)],
    &[("&&", Operator::And)],
    &[("==", Operator::Equal), ("!=", Operator::Unequal)],
    &[("<=", Operator::LessOrEqual), (">=", Operator::MoreOrEqual), ("<", Operator::Less), (">", Operator::More)],
    &[("%", Operator::Remainder)],
];

/// How deep an expression may be nested: real ones are far below it.
const DEEPEST: usize = 40;

impl Plurals {
    /// Read the field `Plural-Forms`; `None` when it cannot be understood.
    pub fn parse(field: &str) -> Option<Plurals> {
        let mut forms = None;
        let mut rule = None;
        for part in field.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (name, value) = part.split_once('=')?;
            match name.trim() {
                "nplurals" => forms = value.trim().parse().ok().filter(|n| (1..=6).contains(n)),
                "plural" => {
                    let written: String = value.chars().filter(|c| !c.is_whitespace()).collect();
                    let mut rest = written.as_str();
                    rule = choice(&mut rest, 0).filter(|_| rest.is_empty());
                }
                _ => {}
            }
        }
        Some(Plurals { forms: forms?, rule: rule? })
    }

    /// One form for every number.
    pub fn one() -> Plurals {
        Plurals { forms: 1, rule: Rule::Value(0) }
    }

    /// Which form the number `n` has. Never one the language does not have.
    pub fn form(&self, n: u64) -> usize {
        usize::try_from(self.rule.value(n)).unwrap_or(0).min(self.forms - 1)
    }
}

impl Rule {
    fn value(&self, n: u64) -> u64 {
        match self {
            Rule::Number => n,
            Rule::Value(v) => *v,
            Rule::Choice(parts) => {
                if parts.0.value(n) != 0 {
                    parts.1.value(n)
                } else {
                    parts.2.value(n)
                }
            }
            Rule::Two(operator, sides) => {
                let (a, b) = (sides.0.value(n), sides.1.value(n));
                match operator {
                    Operator::Or => u64::from(a != 0 || b != 0),
                    Operator::And => u64::from(a != 0 && b != 0),
                    Operator::Equal => u64::from(a == b),
                    Operator::Unequal => u64::from(a != b),
                    Operator::LessOrEqual => u64::from(a <= b),
                    Operator::MoreOrEqual => u64::from(a >= b),
                    Operator::Less => u64::from(a < b),
                    Operator::More => u64::from(a > b),
                    Operator::Remainder => a.checked_rem(b).unwrap_or(0),
                }
            }
        }
    }
}

/// `condition ? this : that`, or what binds more.
fn choice(rest: &mut &str, depth: usize) -> Option<Rule> {
    if depth > DEEPEST {
        return None;
    }
    let condition = two(rest, 0, depth)?;
    let Some(after) = rest.strip_prefix('?') else { return Some(condition) };
    *rest = after;
    let this = choice(rest, depth + 1)?;
    *rest = rest.strip_prefix(':')?;
    let that = choice(rest, depth + 1)?;
    Some(Rule::Choice(Box::new((condition, this, that))))
}

/// Two sides and an operator between them, from the level that binds least.
fn two(rest: &mut &str, level: usize, depth: usize) -> Option<Rule> {
    let Some(operators) = OPERATORS.get(level) else { return one(rest, depth) };
    let mut left = two(rest, level + 1, depth)?;
    while let Some((sign, operator)) = operators.iter().find(|(sign, _)| rest.starts_with(sign)) {
        *rest = &rest[sign.len()..];
        left = Rule::Two(*operator, Box::new((left, two(rest, level + 1, depth)?)));
    }
    Some(left)
}

/// `n`, a number, or an expression in parentheses.
fn one(rest: &mut &str, depth: usize) -> Option<Rule> {
    if let Some(after) = rest.strip_prefix('(') {
        *rest = after;
        let inner = choice(rest, depth + 1)?;
        *rest = rest.strip_prefix(')')?;
        return Some(inner);
    }
    if let Some(after) = rest.strip_prefix('n') {
        *rest = after;
        return Some(Rule::Number);
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let value = rest[..digits].parse().ok()?;
    *rest = &rest[digits..];
    Some(Rule::Value(value))
}
