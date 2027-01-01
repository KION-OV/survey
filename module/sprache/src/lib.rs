//! Die drei Wortlaute werden wie normale Rust-Formate kompiliert. Damit
//! prüft der Compiler jeden Platzhalter. Argumente werden nur einmal ausgewertet.
use proc_macro::{Delimiter, Group, Literal, TokenStream, TokenTree};
use std::collections::HashMap;
use std::sync::LazyLock;
static DATEN: LazyLock<HashMap<&str, [&str; 2]>> = LazyLock::new(|| {
    include_str!("../Katalog.tsv")
        .lines()
        .filter_map(|row| {
            let mut r = row.split('\t');
            Some((r.next()?, [r.next()?, r.next()?]))
        })
        .collect()
});
#[proc_macro]
pub fn satz(input: TokenStream) -> TokenStream {
    let mut args = input.clone().into_iter();
    let mut selector = "crate::sprache::aktiv()".parse::<TokenStream>().unwrap();
    // Bei expliziter Sprache lassen sich persistierte deutsche Titel und
    // lokalisierte Beschriftungen aus genau demselben Ausdruck ableiten.
    if let Some(TokenTree::Ident(name)) = args.clone().next() {
        selector = TokenStream::from(TokenTree::Ident(name));
        args.next();
        if !matches!(args.next(),Some(TokenTree::Punct(c)) if c.as_char()==',') {
            return "compile_error!(\"Komma nach der Sprache fehlt\")"
                .parse()
                .unwrap();
        }
    }
    let Some(TokenTree::Literal(lit)) = args.next() else {
        return "compile_error!(\"Formatausdruck fehlt\")".parse().unwrap();
    };
    let token = lit.to_string();
    let base = &token[1..token.len() - 1];
    let key = base.replace("\\\"", "\"");
    let Some(texte) = DATEN.get(key.as_str()) else {
        return "compile_error!(\"Formatausdruck fehlt im SURVEY-Sprachkatalog\")"
            .parse()
            .unwrap();
    };
    let mut cases = TokenStream::new();
    for (i, lang) in ["De", "It", "En"].iter().enumerate() {
        cases.extend(
            format!("crate::sprache::Sprache::{lang} => ::std::format!")
                .parse::<TokenStream>()
                .unwrap(),
        );
        let mut s = if i == 0 {
            lit.clone()
        } else {
            Literal::string(&texte[i - 1].replace("\\n", "\n").replace("\\x20", " "))
        };
        s.set_span(lit.span());
        let mut fmt = TokenStream::from(TokenTree::Literal(s));
        fmt.extend(args.clone());
        cases.extend([TokenTree::Group(Group::new(Delimiter::Parenthesis, fmt))]);
        cases.extend(",".parse::<TokenStream>().unwrap());
    }
    let mut output = "match".parse::<TokenStream>().unwrap();
    output.extend(selector);
    output.extend([TokenTree::Group(Group::new(Delimiter::Brace, cases))]);
    output
}
