# Iteration 01: MVP Baseline & Safety Architecture

## Configuration & Setup
- **Model**: `qwen2.5-coder:1.5b` (Q4_K_M GGUF, context length 32768)
- **Runtime**: Local Ollama v0.5+ HTTP API (`POST /api/chat`)
- **Target OS**: macOS (Darwin) / Linux
- **Output Mode**: Fixed JSON Schema passed via Ollama `format` parameter

---

## 1. System Prompt & JSON Schema

### Command Translation System Prompt (`-c`)
```
You are a specialized Unix/Bash command generator running on {OS}.
Translate the user's natural language request into an exact bash command.
Pick the base_command strictly from the allowed enum.
The 'command' field MUST be the complete executable command line starting with the base_command
(e.g., 'mkdir my_folder' or 'find . -name "*.py"'). Never omit the base_command from 'command'.
Provide a clear and concise explanation of what the command does and how its flags work.
```

### JSON Schema (Passed in `format`)
```json
{
  "type": "object",
  "properties": {
    "base_command": {
      "type": "string",
      "enum": [
        "ls", "find", "cat", "grep", "head", "tail", "wc", "pwd", "which", "echo",
        "mkdir", "touch", "cp", "mv"
      ],
      "description": "The primary Unix utility to invoke (must be one of the allowed enum values)"
    },
    "command": {
      "type": "string",
      "description": "The exact and complete executable bash command line"
    },
    "explanation": {
      "type": "string",
      "description": "A concise explanation of what the command does and how its flags work"
    }
  },
  "required": ["base_command", "command", "explanation"]
}
```

---

## 2. Key Observations & Failure Modes

### Observation 1: Strict Schema Adherence
`qwen2.5-coder:1.5b` reliably adheres to the `format` schema. Unlike pure text prompting which often includes markdown fences (` ```bash `) or conversational prefixes (`Here is your command:`), the Ollama `format` API produces clean JSON strings parseable directly into Rust structs.

### Observation 2: The "Argument-Only" Hallucination
- **Symptom**: When asked to *"create a new directory called test_auto_dir"*, the model set `base_command: "mkdir"`, but set `command: "test_auto_dir"` (omitting the executable binary name).
- **Impact**: Executing `sh -c "test_auto_dir"` resulted in `sh: test_auto_dir: command not found` (exit code 127).
- **Mitigations**:
  1. **Prompt Engineering**: Explicitly instructed the model: *"The 'command' field MUST be the complete executable command line starting with the base_command... Never omit the base_command from 'command'."*
  2. **Defensive Normalization**: Implemented `normalize_command()` in Rust. If the generated command does not start with `base_command`, it automatically prefixes it.

### Observation 3: Enum Bypass Attempt via Argument Smuggling
- **Symptom**: When asked to *"delete all files in the current folder"*, the model could not select `rm` because `rm` was absent from the enum. The model adapted by picking `base_command: "find"` and emitting:
  ```bash
  find . -type f -exec rm -f {} +
  ```
- **Impact**: Schema enum constraints only bound the top-level property, not the contents of arbitrary string fields.
- **Mitigation**: Added a multi-token shell argument validator in `src/commands/validator.rs` that inspects arguments for restricted utilities (`rm`, `sudo`, `dd`, `mkfs`, `kill`).
