use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Framework {
    Angular,
    Nestjs,
    Hono,
    Nextjs,
}

impl Framework {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Hono => "Hono",
            Self::Nextjs => "Next.js",
            Self::Angular => "Angular",
            Self::Nestjs => "NestJS",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Angular => "angular",
            Self::Nestjs => "nestjs",
            Self::Hono => "hono",
            Self::Nextjs => "nextjs",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "angular" => Some(Self::Angular),
            "nestjs" => Some(Self::Nestjs),
            "hono" => Some(Self::Hono),
            "nextjs" => Some(Self::Nextjs),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameworkRole {
    pub framework: Framework,
    pub role: String,
    pub confidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub file: String,
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

#[derive(Debug, Clone)]
pub struct FunctionFact {
    pub id: String,
    pub name: String,
    pub loc: usize,
    pub nesting_depth: usize,
    pub cyclomatic_complexity: usize,
    pub statement_count: usize,
    pub normalized_body_signature: String,
    pub framework_role: Option<FrameworkRole>,
    pub location: Location,
}

#[derive(Debug, Clone)]
pub struct ClassFact {
    pub file: String,
    pub name: String,
    pub method_ids: Vec<String>,
    pub implements_interfaces: Vec<String>,
    pub framework_role: Option<FrameworkRole>,
    pub location: Location,
}

#[derive(Debug, Clone)]
pub struct CallFact {
    pub callee_expression: String,
    pub is_new_expression: bool,
    pub location: Location,
}

#[derive(Debug, Clone)]
pub struct ExportFact {
    pub file: String,
    pub name: String,
    pub kind: String,
    pub framework_role: Option<FrameworkRole>,
    pub location: Location,
    pub source: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImportFact {
    pub file: String,
    pub source: String,
    pub imported_names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DynamicImportFact {
    pub accessed_name: String,
}

#[derive(Debug, Default)]
pub struct ParsedFacts {
    pub function_facts: Vec<FunctionFact>,
    pub class_facts: Vec<ClassFact>,
    pub call_facts: Vec<CallFact>,
    pub export_facts: Vec<ExportFact>,
    pub import_facts: Vec<ImportFact>,
    pub dynamic_import_facts: Vec<DynamicImportFact>,
    pub skipped_files: Vec<String>,
    pub total_loc: usize,
    pub file_loc_map: IndexMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule_id: String,
    pub principle: String,
    pub severity: String,
    pub confidence: String,
    pub message: String,
    pub location: Location,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    pub findings: Vec<Finding>,
    pub skipped_files: Vec<String>,
    pub score: f64,
    pub framework: String,
    pub frameworks: Vec<Framework>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFrameworkDetection {
    pub primary: String,
    pub frameworks: Vec<Framework>,
    pub is_specialized: bool,
    pub display_name: String,
}
