//! Deterministic local question-answering system (arithmetic, greetings, identity, FAQs, programming KB).
//! Explicitly reports limitations and uses public web search fallback when external information is needed.

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::db::{ChatMessage, SessionAnalysisContext};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterministicQaOutcome {
    pub answered_locally: bool,
    pub category: String,
    pub answer: String,
    pub needs_web_search: bool,
    #[serde(default)]
    pub topic: Option<String>,
}

pub fn answer_deterministic(
    query: &str,
    history: &[ChatMessage],
    last_ctx: Option<&SessionAnalysisContext>,
) -> DeterministicQaOutcome {
    let trimmed = query.trim();
    let low = trimmed.to_ascii_lowercase();

    // 1. Arithmetic evaluator (safe recursive-descent expression parser).
    if let Some(expr_answer) = try_evaluate_arithmetic(trimmed) {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "arithmetic".into(),
            answer: expr_answer,
            needs_web_search: false,
            topic: Some("arithmetic".into()),
        };
    }

    // 2. Greetings.
    let greet_re = Regex::new(
        r"^(?:hi|hello|hey|good\s+morning|good\s+afternoon|good\s+evening|greetings|namaste)[!.,\s]*$",
    )
    .expect("valid regex");
    if greet_re.is_match(&low) {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "greeting".into(),
            answer: "Hello! I am your Ayurvedic & Botanical Decision-Support Assistant. You can upload a medicinal plant/leaf photo, upload a skin condition photo, describe symptoms, ask about medicinal plants, search public websites, or ask basic math and programming reference questions.".into(),
            needs_web_search: false,
            topic: None,
        };
    }

    // 3. Identity / capability questions.
    if low.contains("your name")
        || low.contains("who are you")
        || low.contains("what are you")
        || low.contains("what can you do")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "identity".into(),
            answer: "I am the Ayurvedic AI Assistant (Rust backend). I combine a 391-species BioCLIP 2.5 plant classifier, a 12-class DenseNet201 skin-condition classifier, a 1,700-record symptom triage dataset, a 391-species botanical catalog, public web search, and a deterministic local Q&A knowledge base (note: general Q&A uses local rules and web search rather than a generative LLM).".into(),
            needs_web_search: false,
            topic: Some("assistant_identity".into()),
        };
    }

    // 4. General follow-up elaboration ("Explain that in more detail.") on prior general topic/answer.
    if let Some(ctx) = last_ctx {
        let is_detail_fu = low.contains("in more detail")
            || low.contains("more details")
            || low.contains("explain that")
            || low.contains("elaborate")
            || low.contains("tell me more");
        if is_detail_fu {
            if let Some(ref topic) = ctx.last_general_topic {
                if let Some(deeper) = explain_topic_more_detail(topic) {
                    return DeterministicQaOutcome {
                        answered_locally: true,
                        category: format!("programming_kb_detail:{topic}"),
                        answer: deeper.to_string(),
                        needs_web_search: false,
                        topic: Some(topic.clone()),
                    };
                }
                return DeterministicQaOutcome {
                    answered_locally: false,
                    category: "general_followup_web".into(),
                    answer: String::new(),
                    needs_web_search: true,
                    topic: Some(topic.clone()),
                };
            }
        }

        if (low.contains("previous")
            || low.contains("earlier")
            || low.contains("that plant")
            || low.contains("this plant")
            || low.contains("follow up")
            || low.contains("more about")
            || low.contains("what did we find")
            || low.contains("remind me"))
            && (ctx.predicted_plant.is_some()
                || ctx.skin_top_prediction.is_some()
                || !ctx.matched_species.is_empty())
        {
            let mut parts = Vec::new();
            if let Some(p) = &ctx.predicted_plant {
                parts.push(format!(
                    "Previous plant identification: {} ({}).",
                    p,
                    ctx.predicted_common_name.as_deref().unwrap_or("N/A")
                ));
            }
            if let Some(s) = &ctx.skin_top_prediction {
                parts.push(format!("Previous skin analysis top match: {s}."));
            }
            if !ctx.identified_symptoms.is_empty() {
                parts.push(format!(
                    "Identified symptoms: {}.",
                    ctx.identified_symptoms.join(", ")
                ));
            }
            if !ctx.matched_species.is_empty() {
                parts.push(format!(
                    "Referenced botanical species: {}.",
                    ctx.matched_species.join(", ")
                ));
            }
            if !history.is_empty() {
                parts.push(format!("Session turns recorded: {}.", history.len() / 2));
            }
            return DeterministicQaOutcome {
                answered_locally: true,
                category: "session_followup".into(),
                answer: parts.join(" "),
                needs_web_search: false,
                topic: ctx
                    .predicted_plant
                    .clone()
                    .or_else(|| ctx.skin_top_prediction.clone()),
            };
        }
    }

    // 5. Local programming knowledge base.
    if let Some((topic, kb_answer)) = lookup_programming_kb(&low) {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: format!("programming_kb:{topic}"),
            answer: kb_answer.to_string(),
            needs_web_search: false,
            topic: Some(topic.to_string()),
        };
    }

    // 6. Common predefined FAQs.
    if low.contains("how does plant")
        || low.contains("how many plant")
        || low.contains("supported plant")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "faq_plants".into(),
            answer: "The plant classifier recognizes 391 botanical and medicinal species using BioCLIP 2.5 Huge (ViT-H/14) fine-tuned with a 391-class cosine prototype adapter, backed by 4,993 reference images and morphological metadata.".into(),
            needs_web_search: false,
            topic: Some("faq_plants".into()),
        };
    }
    if low.contains("how many skin")
        || low.contains("supported skin")
        || low.contains("skin condition")
    {
        return DeterministicQaOutcome {
            answered_locally: true,
            category: "faq_skin".into(),
            answer: "The DenseNet201 skin model evaluates 12 categories: Acne, Contact Dermatitis, Drug Rash / Eruption, Eczema / Atopic Dermatitis, Folliculitis, Fungal Infection (Tinea), Herpes (Simplex / Zoster), Impetigo / Bacterial, Insect Bite, Psoriasis, Urticaria (Hives), and Vitiligo. Results are decision-support only, not medical diagnoses.".into(),
            needs_web_search: false,
            topic: Some("faq_skin".into()),
        };
    }

    // 7. Unknown general question -> delegate to public web search & page extraction (honest, no hallucination).
    DeterministicQaOutcome {
        answered_locally: false,
        category: "web_fallback".into(),
        answer: String::new(),
        needs_web_search: true,
        topic: Some(trimmed.to_string()),
    }
}

fn explain_topic_more_detail(topic: &str) -> Option<&'static str> {
    match topic {
        "java_constructors" => Some(
            "Deeper details on Java constructors:\n1. Constructor Overloading: A class can have multiple constructors with different parameter lists (e.g., `Plant()` and `Plant(String name)`).\n2. `this(...)` Chaining: One constructor can call another constructor in the same class via `this(...)` as its very first statement.\n3. `super(...)` Inheritance: A subclass constructor implicitly calls `super()` (parent no-arg constructor) unless you explicitly call `super(args)` as the first statement.\n4. Copy Constructors & Access Modifiers: Constructors can be `public`, `protected`, package-private, or `private` (used in singletons and builders), and are not inherited by subclasses.",
        ),
        "java_oop" => Some(
            "Deeper details on Java OOP:\n1. Encapsulation bundles state and invariants behind `private` fields + validated methods.\n2. Inheritance (`extends`) shares non-private behavior across class hierarchies.\n3. Polymorphism dispatches overridden instance methods at runtime (`@Override`) and supports multiple `interface` contracts.\n4. Abstraction hides implementation details behind `interface` / `abstract class` contracts.",
        ),
        "python_basics" => Some(
            "Deeper details on Python functions:\nFunctions are first-class objects defined with `def`, support default arguments, `*args`/`**kwargs`, type hints (`def f(x: int) -> int`), and docstrings (`\"\"\"...\"\"\"`). Local variables stay scoped to the function unless returned.",
        ),
        "rust_ownership" => Some(
            "Deeper details on Rust ownership & borrowing:\n1. Ownership: Assigning or passing a non-`Copy` type moves ownership; the previous binding becomes unusable at compile time.\n2. Borrowing rules: At any time you can have either ANY number of shared `&T` references OR exactly ONE mutable `&mut T` reference—preventing data races.\n3. Lifetimes (`'a`) ensure references never outlive the data they point to.",
        ),
        "sql_basics" => Some(
            "Deeper details on SQL joins & queries:\n- `INNER JOIN` keeps only matching rows in both tables.\n- `LEFT JOIN` keeps all left-table rows (with `NULL` when no right match).\n- Execution order is logically `FROM` -> `JOIN` -> `WHERE` -> `GROUP BY` -> `HAVING` -> `SELECT` -> `ORDER BY` -> `LIMIT`.",
        ),
        "binary_search" => Some(
            "Deeper details on Binary Search:\nRequires random-access sorted order; maintains `[lo, hi]` bounds, inspects `mid = lo + (hi - lo) / 2` (avoiding integer overflow), runs in O(log n) time and O(1) space iteratively.",
        ),
        "assistant_identity" => Some(
            "System architecture details: Requests flow through Input Validation (A1), Model-Exact Preprocessing (A2), BioCLIP 2.5 ONNX for 391 plants (A5), DenseNet201 ONNX + 1,700-record symptom triage for skin/symptoms (A4), Botanical & Safety Mapping (A6), Grounded Explanation Assembly (A3), SQLite session persistence, and SSRF-protected web search fallback.",
        ),
        _ => None,
    }
}

fn lookup_programming_kb(low: &str) -> Option<(&'static str, &'static str)> {
    if low.contains("java") && low.contains("constructor") {
        return Some((
            "java_constructors",
            "In Java, a constructor is a special block/method inside a class that shares the exact same name as the class, has no return type (not even void), and runs automatically when an object is created with `new` to initialize its fields.\n\nExample:\n```java\npublic class Plant {\n    String name;\n    // Parameterized constructor\n    public Plant(String name) {\n        this.name = name;\n    }\n}\nPlant neem = new Plant(\"Azadirachta indica\");\n```\nIf you do not define any constructor, Java provides a default no-argument constructor automatically; once you define any constructor, you must explicitly define a no-arg constructor if you still need one.",
        ));
    }
    if low.contains("java")
        && (low.contains("inheritance") || low.contains("extends") || low.contains("oop"))
    {
        return Some((
            "java_oop",
            "Java supports core Object-Oriented Programming concepts: Encapsulation (private fields with getters/setters), Inheritance (`class Sub extends Super`), Polymorphism (method overriding & interfaces), and Abstraction (`abstract class` and `interface`).",
        ));
    }
    if low.contains("python")
        && (low.contains("add")
            || low.contains("hello")
            || low.contains("simple")
            || low.contains("program")
            || low.contains("function"))
    {
        return Some((
            "python_basics",
            "Here is a simple Python program defining a function to add two numbers:\n```python\ndef add_numbers(a: float, b: float) -> float:\n    return a + b\n\nif __name__ == \"__main__\":\n    print(\"Sum:\", add_numbers(2, 3))\n```",
        ));
    }
    if low.contains("rust") && (low.contains("ownership") || low.contains("borrow")) {
        return Some((
            "rust_ownership",
            "In Rust, every value has a single owner variable. When the owner goes out of scope, the value is dropped. You can either move ownership or borrow references (`&T` for shared immutable borrows, or `&mut T` for one exclusive mutable borrow at a time), guaranteeing memory safety at compile time without a garbage collector.",
        ));
    }
    if low.contains("sql") && (low.contains("join") || low.contains("select")) {
        return Some((
            "sql_basics",
            "In SQL, `SELECT` queries columns from tables and `JOIN` combines related rows across tables:\n```sql\nSELECT p.scientific_name, m.symptom_keyword\nFROM plants p\nINNER JOIN mappings m ON m.plant_id = p.id;\n```",
        ));
    }
    if low.contains("binary search") {
        return Some((
            "binary_search",
            "Binary search finds a target in a sorted array in O(log n) time by repeatedly comparing the middle element and halving the search interval.",
        ));
    }
    None
}

fn try_evaluate_arithmetic(input: &str) -> Option<String> {
    // Strip common prefixes like "what is", "calculate", "compute", "evaluate", trailing "?" / "="
    let prefix_re =
        Regex::new(r"(?i)^\s*(?:what\s+is|calculate|compute|evaluate|solve)\s+").ok()?;
    let stripped = prefix_re.replace(input.trim(), "");
    let expr_str = stripped.trim().trim_end_matches(['?', '=', ' ']).trim();

    if expr_str.is_empty()
        || !expr_str.chars().all(|c| {
            c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '^' | '.' | '(' | ')' | ' ')
        })
    {
        return None;
    }
    // Must contain at least one operator so standalone numbers like "2026" aren't treated as math expressions.
    if !expr_str
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^'))
    {
        return None;
    }

    let tokens = tokenize_expr(expr_str)?;
    let mut pos = 0usize;
    let val = parse_expr(&tokens, &mut pos)?;
    if pos != tokens.len() || !val.is_finite() {
        return None;
    }
    let formatted = if (val - val.round()).abs() < 1e-9 {
        format!("{}", val.round() as i64)
    } else {
        format!("{:.6}", val)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    };
    Some(format!("{expr_str} = {formatted}"))
}

#[derive(Debug, Clone)]
enum MathTok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize_expr(s: &str) -> Option<Vec<MathTok>> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: f64 = chars[start..i].iter().collect::<String>().parse().ok()?;
            out.push(MathTok::Num(num));
            continue;
        }
        match c {
            '+' | '-' | '*' | '/' | '^' => out.push(MathTok::Op(c)),
            '(' => out.push(MathTok::LParen),
            ')' => out.push(MathTok::RParen),
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

fn parse_expr(toks: &[MathTok], pos: &mut usize) -> Option<f64> {
    let mut left = parse_term(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            MathTok::Op('+') => {
                *pos += 1;
                left += parse_term(toks, pos)?;
            }
            MathTok::Op('-') => {
                *pos += 1;
                left -= parse_term(toks, pos)?;
            }
            _ => break,
        }
    }
    Some(left)
}

fn parse_term(toks: &[MathTok], pos: &mut usize) -> Option<f64> {
    let mut left = parse_power(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            MathTok::Op('*') => {
                *pos += 1;
                left *= parse_power(toks, pos)?;
            }
            MathTok::Op('/') => {
                *pos += 1;
                let rhs = parse_power(toks, pos)?;
                if rhs.abs() < 1e-12 {
                    return None;
                }
                left /= rhs;
            }
            _ => break,
        }
    }
    Some(left)
}

fn parse_power(toks: &[MathTok], pos: &mut usize) -> Option<f64> {
    let base = parse_unary(toks, pos)?;
    if *pos < toks.len() {
        if let MathTok::Op('^') = toks[*pos] {
            *pos += 1;
            let exp = parse_power(toks, pos)?;
            return Some(base.powf(exp));
        }
    }
    Some(base)
}

fn parse_unary(toks: &[MathTok], pos: &mut usize) -> Option<f64> {
    if *pos < toks.len() {
        match toks[*pos] {
            MathTok::Op('-') => {
                *pos += 1;
                return Some(-parse_unary(toks, pos)?);
            }
            MathTok::Op('+') => {
                *pos += 1;
                return parse_unary(toks, pos);
            }
            _ => {}
        }
    }
    parse_primary(toks, pos)
}

fn parse_primary(toks: &[MathTok], pos: &mut usize) -> Option<f64> {
    if *pos >= toks.len() {
        return None;
    }
    match &toks[*pos] {
        MathTok::Num(n) => {
            *pos += 1;
            Some(*n)
        }
        MathTok::LParen => {
            *pos += 1;
            let v = parse_expr(toks, pos)?;
            match toks.get(*pos) {
                Some(MathTok::RParen) => {
                    *pos += 1;
                    Some(v)
                }
                _ => None,
            }
        }
        _ => None,
    }
}
