# Iteration 03: Dynamic Command Registry & Semantic Action Architecture

## 1. Problem Statement

In Iterations 01 and 02, the LLM was tasked with both understanding natural language AND generating raw shell command strings. This caused critical failure modes:
1. **Shell Quoting & Argument Splitting Failures**:
   - Query: `"make a folder named 'hello world'"`
   - Output: `mkdir hello world` (creating two separate directories `hello` and `world` instead of one).
2. **Flag Hallucinations & Syntax Errors**:
   - Query: `"find every Python file under my home directory"`
   - Output: `find .*\.py$` (treating find as regex or generating invalid flag sequences).
3. **Execution Boundary Violations**:
   - Attempting to run `cd` in a child subshell (`sh -c cd ...`), which failed to change the parent terminal's working directory.
4. **Shell Injection Risks**:
   - Relying on `sh -c "<string>"` exposed argument interpolation to subshell parsing and glob expansions.

---

## 2. The Solution: Semantic Action Architecture

Instead of having the LLM construct raw shell commands, Rusty Terminal now restricts the LLM to deciding **intent and semantic parameters**, while Rust deterministically controls **validation, argument construction, and execution**:

```text
User Natural Language ("make a folder named 'hello world'")
         │
         ▼
     LLM (Ollama)
         │  (Emits typed Semantic Action IR conforming to oneOf schema)
         ▼
  1. Deserialize (into ActionIR with strongly typed SupportedCommand enum)
         │
         ▼
  2. Identify Action (e.g. SupportedCommand::Mkdir)
         │
         ▼
  3. Validate Parameters (strictly rejects unknown parameters)
         │
         ▼
  4. Apply Defaults (semantic defaults from CommandSpec)
         │
         ▼
  5. Resolve Paths (safe ~ expansion and natural language path normalization)
         │
         ▼
  6. Build argv (CommandBuilder produces exact Vec<String> arguments)
         │
         ▼
  7. Policy Engine (checks CapabilitySet: auto-run vs confirmation prompt)
         │
         ▼
  8. Execution Backend (ExecutionTarget::Process vs ExecutionTarget::Builtin)
```

---

## 3. Core Architectural Components

### 1. `SupportedCommand` Enum
The enum serves as the Rust capability boundary:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportedCommand {
    List,
    Find,
    Copy,
    Move,
    Mkdir,
    ChangeDirectory,
    Grep,
}
```

### 2. Action-Specific `anyOf` Schema Generator (`src/registry/schema.rs`)
The `CommandRegistry` is the single source of truth. It dynamically generates an action-discriminated schema where each command only exposes its own parameters, and strictly enforces `additionalProperties: false`.

### 3. Separation of `CommandSpec` from `ExecutionBackend`
- **`ExecutionTarget::Process`**: Invokes `std::process::Command::new(executable).args(argv)` directly (NO `sh -c`).
- **`ExecutionTarget::Builtin`**: Handles special built-ins like `change_directory` that operate across process boundaries.

### 4. Extensible Capabilities & Policy Engine
Each command declares a `CapabilitySet` (`FileSystemRead`, `FileSystemWrite`, `EnvironmentStateChange`, etc.). The `PolicyEngine` determines whether confirmation is required before execution.

---

## 4. Empirical Verification & Test Results

### Test Case 1: Quoting with Spaces in Directory Name
- **Input**: `make a folder named 'hello world'`
- **Action IR**:
  ```json
  {
    "action": "mkdir",
    "parameters": {
      "path": "hello world",
      "parents": false
    }
  }
  ```
- **Built Target**:
  - `executable: "mkdir"`
  - `argv: ["hello world"]` (exact count: 1 argument!)
- **Filesystem Verification**:
  ```bash
  $ ls -ld "hello world"
  drwxr-xr-x@ 2 madhuryatelang staff 64 Sep 15 02:04 hello world
  $ ls -ld hello
  ls: hello: No such file or directory
  ```
  *Result: Successfully created exactly ONE directory with a space in its name.*

### Test Case 2: Extensibility Test with `grep`
- **Input**: `search recursively for TODO in src`
- **Action IR**:
  ```json
  {
    "action": "grep",
    "parameters": {
      "pattern": "TODO",
      "path": "src",
      "recursive": true,
      "ignore_case": false
    }
  }
  ```
- **Built Target**: `grep -R TODO src`
- **Execution**: Found matching TODO patterns in `src/` without invoking shell interpolation.

### Test Case 3: Process Boundary with `change_directory`
- **Input**: `go to ~/Documents`
- **Action IR**: `change_directory`, `path: "/Users/.../Documents"`
- **Built Target**: `ExecutionTarget::Builtin(ChangeDirectory)`
- **Output**:
  ```text
  --- Builtin: change_directory ---
  Target directory exists.

  Note: A child process cannot change the working directory of your parent shell.
  To navigate to this directory in your shell, run:
    cd "/Users/madhuryatelang/Documents"
  ```

### Test Case 4: Explicit Unsupported Action
- **Input**: `install Firefox`
- **Action IR**:
  ```json
  {
    "action": "unsupported",
    "reason": "The user request to 'install Firefox' is outside the capabilities of the available actions..."
  }
  ```
- **Output**: Clean `=== Action Not Supported ===` banner without hallucinating unrelated commands like `cp`.
