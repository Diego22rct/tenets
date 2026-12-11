pub mod c_like;
pub mod go;
pub mod python;
pub mod rust_lang;

use crate::adapter::parse_ts_js_file;
use crate::types::ParsedFacts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanguageId {
    TypeScript,
    JavaScript,
    Python,
    Rust,
    Go,
    Java,
    CSharp,
    Dart,
}

impl LanguageId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TypeScript => "typescript",
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Rust => "rust",
            Self::Go => "go",
            Self::Java => "java",
            Self::CSharp => "csharp",
            Self::Dart => "dart",
        }
    }
}

pub trait LanguageAdapter: Send + Sync {
    fn id(&self) -> LanguageId;
    fn extensions(&self) -> &'static [&'static str];
    fn matches_file(&self, path: &str) -> bool {
        self.extensions().iter().any(|ext| path.ends_with(ext))
    }
    fn parse_file(&self, file: &str, source: &str, facts: &mut ParsedFacts) -> bool;
}

struct TypeScriptAdapter;
impl LanguageAdapter for TypeScriptAdapter {
    fn id(&self) -> LanguageId {
        LanguageId::TypeScript
    }
    fn extensions(&self) -> &'static [&'static str] {
        &[".ts", ".tsx"]
    }
    fn matches_file(&self, path: &str) -> bool {
        !path.ends_with(".d.ts") && (path.ends_with(".ts") || path.ends_with(".tsx"))
    }
    fn parse_file(&self, file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
        parse_ts_js_file(file, source, facts)
    }
}

struct JavaScriptAdapter;
impl LanguageAdapter for JavaScriptAdapter {
    fn id(&self) -> LanguageId {
        LanguageId::JavaScript
    }
    fn extensions(&self) -> &'static [&'static str] {
        &[".js", ".jsx", ".mjs", ".cjs"]
    }
    fn parse_file(&self, file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
        parse_ts_js_file(file, source, facts)
    }
}

struct PythonAdapter;
impl LanguageAdapter for PythonAdapter {
    fn id(&self) -> LanguageId {
        LanguageId::Python
    }
    fn extensions(&self) -> &'static [&'static str] {
        &[".py"]
    }
    fn parse_file(&self, file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
        python::parse_python_file(file, source, facts)
    }
}

struct GoAdapter;
impl LanguageAdapter for GoAdapter {
    fn id(&self) -> LanguageId {
        LanguageId::Go
    }
    fn extensions(&self) -> &'static [&'static str] {
        &[".go"]
    }
    fn parse_file(&self, file: &str, source: &str, facts: &mut ParsedFacts) -> bool {
        go::parse_go_file(file, source, facts)
    }
}

static TS: TypeScriptAdapter = TypeScriptAdapter;
static JS: JavaScriptAdapter = JavaScriptAdapter;
static PY: PythonAdapter = PythonAdapter;
static GO: GoAdapter = GoAdapter;

// Public support stays limited to adapters with a parser and characterization
// coverage appropriate for the first polyglot release. Other parser prototypes
// remain available for development, but are not routed by the CLI yet.
static ADAPTERS: &[&dyn LanguageAdapter] = &[&TS, &JS, &PY, &GO];

pub fn all_adapters() -> &'static [&'static dyn LanguageAdapter] {
    ADAPTERS
}

pub fn adapter_for_file(path: &str) -> Option<&'static dyn LanguageAdapter> {
    all_adapters()
        .iter()
        .copied()
        .find(|a| a.matches_file(path))
}

pub fn is_supported_source_file(path: &str) -> bool {
    adapter_for_file(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::run_all_rules;

    #[test]
    fn javascript_adapter_detects_nesting_and_duplicates() {
        let src = r#"
export function deep(a, b, c, d, e) {
  if (a) { if (b) { if (c) { if (d) { if (e) { return 1; } } } } }
  return 0;
}
export function dupA(x) {
  const a = x + 1;
  const b = a * 2;
  const c = b - 3;
  return c;
}
export function dupB(y) {
  const p = y + 1;
  const q = p * 2;
  const r = q - 3;
  return r;
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(
            adapter_for_file("app.js")
                .unwrap()
                .parse_file("app.js", src, &mut facts)
        );
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(findings.iter().any(|f| f.rule_id == "dry/exact-duplicate"));
    }

    #[test]
    fn typescript_adapter_handles_tsx_and_generic_methods() {
        let src = r#"
type Item = { value: number };
export class ItemService {
  async load<T extends Item>(value: T): Promise<T> {
    if (value.value > 0) {
      return value;
    }
    return value;
  }
}
export const View = () => <section aria-label="items">Items</section>;
"#;
        let mut facts = ParsedFacts::default();
        assert!(adapter_for_file("service.tsx").unwrap().parse_file(
            "service.tsx",
            src,
            &mut facts
        ));
        assert!(facts.function_facts.iter().any(|f| f.name == "load"));
        assert!(facts.class_facts.iter().any(|f| f.name == "ItemService"));
        assert!(facts.file_loc_map.contains_key("service.tsx"));
    }

    #[test]
    fn public_adapter_registry_matches_first_release_support() {
        let supported = [
            "src/main.ts",
            "src/main.tsx",
            "src/main.js",
            "src/main.jsx",
            "src/main.mjs",
            "src/main.cjs",
            "src/main.py",
            "src/main.go",
        ];
        let deferred = [
            "src/main.java",
            "src/main.cs",
            "src/main.rs",
            "src/main.dart",
        ];

        for path in supported {
            assert!(
                is_supported_source_file(path),
                "expected {path} to be supported"
            );
        }
        for path in deferred {
            assert!(
                !is_supported_source_file(path),
                "expected {path} to be deferred"
            );
        }
        assert!(!is_supported_source_file("types.d.ts"));
    }

    #[test]
    fn python_adapter_detects_nesting_dip_and_duplicates() {
        let src = r#"
class Service:
    def run(self):
        client = HttpClient()
        return client.get()

def deep_nest(a, b, c, d, e):
    if a:
        if b:
            if c:
                if d:
                    if e:
                        return 1
    return 0

def dup_one(x):
    a = x + 1
    b = a * 2
    c = b - 3
    return c

def dup_two(y):
    p = y + 1
    q = p * 2
    r = q - 3
    return r
"#;
        let mut facts = ParsedFacts::default();
        assert!(
            adapter_for_file("service.py")
                .unwrap()
                .parse_file("service.py", src, &mut facts)
        );
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(findings.iter().any(|f| f.rule_id == "dry/exact-duplicate"));
    }

    #[test]
    fn python_adapter_handles_async_methods_and_multiline_strings() {
        let src = r#"
class Store:
    """The brace characters { } here are documentation, not code."""
    async def fetch(self, client):
        if client:
            return await client.get()
        return None

async def load_many(items):
    return [item async for item in items]
"#;
        let mut facts = ParsedFacts::default();
        assert!(
            adapter_for_file("store.py")
                .unwrap()
                .parse_file("store.py", src, &mut facts)
        );
        assert!(facts.function_facts.iter().any(|f| f.name == "fetch"));
        assert!(facts.function_facts.iter().any(|f| f.name == "load_many"));
        assert_eq!(facts.class_facts.len(), 1);
        assert_eq!(facts.total_loc, 10);
    }

    #[test]
    fn rust_adapter_detects_nesting_dip_and_single_impl() {
        let src = r#"
pub trait Repo {
    fn save(&self);
}
pub struct PgRepo;
impl Repo for PgRepo {
    fn save(&self) {
        let _c = DbConn::new();
    }
}
pub fn deep(a: bool, b: bool, c: bool, d: bool, e: bool) -> i32 {
    if a {
        if b {
            if c {
                if d {
                    if e {
                        return 1;
                    }
                }
            }
        }
    }
    0
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(rust_lang::parse_rust_file("repo.rs", src, &mut facts));
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "yagni/single-impl-interface")
        );
    }

    #[test]
    fn go_adapter_detects_nesting_dip_and_unused_export() {
        let src = r#"
package billing

type Service struct{}

func (s *Service) Charge() {
    c := &StripeClient{}
    _ = c
}

func Deep(a, b, c, d, e bool) int {
    if a {
        if b {
            if c {
                if d {
                    if e {
                        return 1
                    }
                }
            }
        }
    }
    return 0
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(
            adapter_for_file("billing.go")
                .unwrap()
                .parse_file("billing.go", src, &mut facts)
        );
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(findings.iter().any(|f| f.rule_id == "yagni/unused-export"));
    }

    #[test]
    fn go_adapter_detects_pointer_and_value_composite_literals() {
        let src = r#"
package service

type Client struct{}
type Service struct{}

func (s *Service) run(enabled bool) {
    pointerClient := &Client{}
    valueClient := Client{}
    if enabled {
    }
    for {
        break
    }
    switch {
    }
    select {
    }
    _, _ = pointerClient, valueClient
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(
            adapter_for_file("service.go")
                .unwrap()
                .parse_file("service.go", src, &mut facts)
        );
        let direct_instantiations: Vec<_> = facts
            .call_facts
            .iter()
            .filter(|fact| fact.is_new_expression)
            .map(|fact| fact.callee_expression.as_str())
            .collect();
        assert_eq!(direct_instantiations, ["Client", "Client"]);
    }

    #[test]
    fn go_adapter_rejects_invalid_syntax_instead_of_emitting_partial_facts() {
        let mut facts = ParsedFacts::default();
        assert!(!go::parse_go_file(
            "broken.go",
            "package sample\nfunc broken( {\n",
            &mut facts
        ));
        assert!(facts.function_facts.is_empty());
        assert!(facts.class_facts.is_empty());
    }

    #[test]
    fn java_adapter_detects_nesting_dip_and_single_impl() {
        let src = r#"
public class OrderService implements OrderRepo {
    public void process(boolean a, boolean b, boolean c, boolean d, boolean e) {
        PaymentGateway gw = new PaymentGateway();
        if (a) {
            if (b) {
                if (c) {
                    if (d) {
                        if (e) {
                            gw.charge();
                        }
                    }
                }
            }
        }
    }
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(c_like::parse_c_like_file(
            "OrderService.java",
            src,
            c_like::CLikeFlavor::Java,
            &mut facts
        ));
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "yagni/single-impl-interface")
        );
    }

    #[test]
    fn csharp_adapter_detects_nesting_dip_and_single_impl() {
        let src = r#"
namespace Billing {
    public class InvoiceService : IInvoiceRepo {
        public void Send(bool a, bool b, bool c, bool d, bool e) {
            var mailer = new SmtpClient();
            if (a) {
                if (b) {
                    if (c) {
                        if (d) {
                            if (e) {
                                mailer.Send();
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(c_like::parse_c_like_file(
            "InvoiceService.cs",
            src,
            c_like::CLikeFlavor::CSharp,
            &mut facts
        ));
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "yagni/single-impl-interface")
        );
    }

    #[test]
    fn dart_adapter_detects_nesting_dip_and_duplicates() {
        let src = r#"
class UserRepo implements Repository {
  void fetch(bool a, bool b, bool c, bool d, bool e) {
    final client = ApiClient();
    if (a) {
      if (b) {
        if (c) {
          if (d) {
            if (e) {
              client.get();
            }
          }
        }
      }
    }
  }
}

int dupOne(int x) {
  final a = x + 1;
  final b = a * 2;
  final c = b - 3;
  return c;
}

int dupTwo(int y) {
  final p = y + 1;
  final q = p * 2;
  final r = q - 3;
  return r;
}
"#;
        let mut facts = ParsedFacts::default();
        assert!(c_like::parse_c_like_file(
            "user_repo.dart",
            src,
            c_like::CLikeFlavor::Dart,
            &mut facts
        ));
        let findings = run_all_rules(&facts);
        assert!(findings.iter().any(|f| f.rule_id == "kiss/nesting-depth"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "dip/direct-instantiation")
        );
        assert!(findings.iter().any(|f| f.rule_id == "dry/exact-duplicate"));
        assert!(
            findings
                .iter()
                .any(|f| f.rule_id == "yagni/single-impl-interface")
        );
    }
}
