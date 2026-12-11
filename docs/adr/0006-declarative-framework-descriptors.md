# Declarative Framework Descriptors and Fact-Scoped Role Suppression

## Status
Accepted

## Context
Framework awareness in `tenets` was originally implemented as imperative `if` chains over `package.json` dependencies and import paths for four TypeScript frameworks (`angular`, `nestjs`, `hono`, `nextjs`). As `tenets` expands to Python, Go, Java, and C#, we had to decide whether frameworks contribute their own bespoke rules (e.g. Spring field injection, Django fat models), how frameworks are registered across disparate manifest formats (`go.mod`, `pyproject.toml`, `pom.xml`, `.csproj`), and how multi-framework monorepos are handled.

## Decision
1. **Tuning and Suppression, Not Rule Gating**:
   - Frameworks do **not** ship bespoke rules or gate the rule catalog. The rule catalog remains 100% universal across all languages and frameworks.
   - Framework detection exists to classify facts with semantic `FrameworkRole`s (e.g. `route-handler`, `controller`, `middleware`, `service`, `component`, `entry-point`, `model`), allowing universal rules (such as `yagni/unused-export`) to suppress false positives on framework-invoked entry points.
2. **Declarative Framework Descriptors**:
   - Frameworks are defined as declarative data descriptors rather than imperative code:
     ```ts
     export interface FrameworkDescriptor {
       id: string;
       displayName: string;
       language: Language;
       manifestDependencies: readonly string[];
       importPrefixes: readonly string[];
       pathPatterns?: readonly string[];
     }
     ```
   - A shared detection engine in core checks manifest dependencies across package managers (`package.json`, `go.mod`, `pyproject.toml`, `pom.xml`, `.csproj`) and import specifiers against these descriptors, eliminating procedural boilerplate.
3. **Standardized Role Taxonomy**:
   - Descriptors are partitioned by language, but `FrameworkRole.role` remains a standardized, closed semantic vocabulary across all frameworks (`route-handler`, `controller`, `middleware`, `service`, `component`, `entry-point`, `model`).
4. **Fact-Scoped Multi-Framework Support**:
   - In polyglot repositories or monorepos, multiple frameworks operate simultaneously without conflict because framework roles attach directly to individual facts.
   - `AnalysisResult.frameworks: string[]` reports all detected frameworks. The legacy singular `framework` property is preserved as a backward-compatible display fallback.

## Consequences
- **Positive**: Prevents a combinatorial explosion of framework-specific rules while maintaining high precision for entry-point detection.
- **Positive**: Adding framework support in any ecosystem requires only a declarative descriptor rather than imperative inspection logic.
- **Positive**: Seamless multi-framework support in monorepos without arbitrary "primary" framework conflicts.
- **Negative**: Framework-specific code smells that cannot be generalized to universal SOLID/DRY/KISS/YAGNI principles are not checked by `tenets`.
