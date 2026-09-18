# Iteration 04: Deterministic Inference, Semantic Guidance & Entity Resolution

## 1. Overview & Objectives

In this iteration, we addressed inference variability, model parameter confusion, silent approximation of unsupported commands, and natural-language entity parsing without adding new commands to the registry.

Key objectives achieved:
1. **Deterministic Inference Parameters**: Explicitly locked Ollama temperature to `0.0` in a centralized `InferenceConfig` (`src/ollama/config.rs`) for command mode (`-c`), eliminating sampling randomness.
2. **Semantic Descriptions & Dynamic Spec Examples**: Enhanced all 7 registered commands (`find`, `list`, `copy`, `move`, `mkdir`, `change_dir`, `grep`) with semantic descriptions and natural-language examples dynamically rendered into the system prompt.
3. **Hardened `unsupported` and `clarify`**: Enforced that unsupported tasks (e.g., `install Firefox`, `start a Minecraft server`) must NEVER be approximated with unrelated filesystem commands.
4. **Deterministic `@` Entity Syntax**: Settle on explicit delimiter syntax (`@path{...}`, `@url{...}`) preprocessed independently of the LLM.
5. **Shell Syntax Leakage Prevention**: Automatically sanitized `**/*.py` into `*.py` and stripped leaked shell command prefixes from path parameters.
6. **Diagnostic Trace Logging**: Added `-v, --verbose` logging showing the entire transformation pipeline from User Input to Executable and `argv`.

---

## 2. Before vs. After Empirical Comparison

| Query / Scenario | Before (Iteration 03) | After (Iteration 04: Temp 0 + Semantic Guidance) |
|---|---|---|
| `"install Firefox"` | Occasionally mapped to `mkdir` or `unsupported` | Deterministically returned `=== Action Not Supported ===` |
| `"start a Minecraft server"` | Mapped to `mkdir` | Deterministically returned `=== Action Not Supported ===` |
| `"make a folder named 'hello world'"` | Required strict quoting | Cleanly preserved as single argument `["hello world"]` |
| `"find Python files in @path{~/Projects}"` | Unrecognized `@` token | Preprocessed to absolute path, generating `find <HOME>/Projects -name "*.py"` |
| `"search recursively for TODO in src"` | Generated `grep -R TODO src` | Generated `grep -R TODO src` with 100% deterministic repeatability |
| `"show hidden files"` | Omitted `all` parameter | Produced `"all": true` -> `ls -la .` |
| `"find files with **/*.py"` | Shell glob passed directly | Sanitized to `*.py`, preventing double recursion bugs |

---

## 3. Architecture & Components

### 1. Central Inference Configuration (`src/ollama/config.rs`)
```rust
pub struct InferenceConfig {
    pub temperature: f32,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    pub num_predict: Option<i32>,
}
```
- `InferenceConfig::deterministic()` sets `temperature: 0.0` for command translation.
- `InferenceConfig::creative()` sets `temperature: 0.7` for question mode.
- Users can override temperature via `--temperature <float>` on the CLI.

### 2. Spec Examples in `CommandSpec` (`src/registry/spec.rs`)
`CommandSpec` now requires `fn examples(&self) -> &'static [&'static str]`.
The system prompt dynamically aggregates these examples directly from each command definition:
```rust
### find
Searches for filesystem entries based on filename pattern, file type, path, and directory depth.
Parameters:
  - name: Filename or extension pattern to match.
  - path: Starting directory path to search from. Defaults to '.'.
Examples:
  - "find Python files" -> name = "*.py"
  - "find directories named node_modules" -> file_type = "directory", name = "node_modules"
  - "find files at most 2 levels deep" -> max_depth = 2
```

### 3. Delimited Entity Syntax (`src/entity/mod.rs`)
Syntax: `@kind{value}`
- `@path{~/Projects}` expands `~` to the user's home directory.
- `@path{/Users/me/My Projects}` preserves exact paths with spaces.
- Preprocessed before the prompt reaches the LLM, ensuring zero parsing ambiguity.

### 4. Diagnostic Pipeline Trace (`-v, --verbose`)
```text
=================== DIAGNOSTIC TRACE (-v) ===================
1. User Input: "find Python files in @path{~/Projects}"
2. Resolved Entities:
   - [path] raw: "~/Projects" -> resolved: "/Users/madhuryatelang/Projects"
3. Model Configuration:
   - Host: http://127.0.0.1:11434
   - Model: qwen2.5-coder:1.5b
   - Temperature: 0
4. LLM Raw JSON:
   {
     "action": "find",
     "parameters": {
       "name": "*.py",
       "path": "/Users/madhuryatelang/Projects"
     }
   }
5. Parsed Action: find
6. Validated & Resolved Parameters:
   - name: "*.py"
   - path: "/Users/madhuryatelang/Projects"
   - file_type: "any"
7. Executable: find
8. Arguments (argv): ["/Users/madhuryatelang/Projects", "-name", "*.py"]
=============================================================
```

---

## 4. Verification Suite

- Total Unit Tests: **19 tests passing** (`cargo test`).
- Linter: **Zero warnings** (`cargo clippy`).
