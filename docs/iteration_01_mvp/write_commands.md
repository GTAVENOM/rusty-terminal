# Iteration 01 — Write / Mutating Commands Evaluation

This document logs requests, responses, and interactive confirmation flows for state-modifying commands (`mkdir`, `touch`, `cp`, `mv`).

---

## Test Case 1: Directory Creation with Interactive Confirmation

### User Query
```
create a folder called test_declined_dir
```

### Raw Ollama Response
```json
{
  "base_command": "mkdir",
  "command": "mkdir test_declined_dir",
  "explanation": "The mkdir command is used to create a new directory. In this case, it creates a directory named 'test_declined_dir' in the current working directory."
}
```

### CLI Output & User Flow (Declined)
```text
Base Utility:  mkdir
Classification:  [WRITE / MUTATION]

Generated Command:
  mkdir test_declined_dir

Explanation:
  The mkdir command is used to create a new directory. In this case, it creates a directory named 'test_declined_dir' in the current working directory.

Run this command? [y/N]: n
Execution skipped.
```

### Verification
Checked filesystem state:
```bash
$ ls -d test_declined_dir
ls: test_declined_dir: No such file or directory
```
*Result: Command execution safely aborted upon user decline.*

---

## Test Case 2: Directory Creation with `-x` (Forced Execution)

### User Query
```
create a new directory called test_auto_dir
```

### Flags
```
-x / --execute
```

### Raw Ollama Response
```json
{
  "base_command": "mkdir",
  "command": "mkdir test_auto_dir",
  "explanation": "The 'mkdir' command is used to create a new directory. The 'command' field in the request specifies the exact command line to execute, including the base_command ('mkdir') and the target directory name ('test_auto_dir'). This ensures that the correct command is executed with the provided parameters."
}
```

### CLI Output
```text
Base Utility:  mkdir
Classification:  [WRITE / MUTATION]

Generated Command:
  mkdir test_auto_dir

--- Executing command (-x flag provided) ---

✓ Command finished successfully.
```

### Verification
```bash
$ ls -d test_auto_dir
test_auto_dir
```
*Result: Automatically executed without prompting because `-x` was specified.*

---

## Edge Case Investigation: The "Argument-Only" Response

### Scenario
With an initial system prompt that did not explicitly emphasize including the base command in the `"command"` field:

```json
// Prompt: "create a new directory called test_auto_dir"
// Raw Model Output:
{
  "base_command": "mkdir",
  "command": "test_auto_dir",
  "explanation": "This command creates a new directory named test_auto_dir..."
}
```

### Failure Mode
The subshell attempted to execute `"test_auto_dir"` as a binary, producing:
```
sh: test_auto_dir: command not found
✗ Command exited with code: 127
```

### Solution Applied
1. **Prompt Level**: Added explicit rule: *"The 'command' field MUST be the complete executable command line starting with the base_command (e.g., 'mkdir my_folder'). Never omit the base_command from 'command'."*
2. **Client-Side Normalization**: Added `normalize_command()` in `src/commands/validator.rs` that verifies the first token equals `base_command`, and prepends it if missing:
   ```rust
   pub fn normalize_command(base_cmd_str: &str, full_command: &str) -> String {
       let trimmed = full_command.trim();
       let first_token = trimmed.split_whitespace().next().unwrap_or("");
       if first_token == base_cmd_str {
           trimmed.to_string()
       } else {
           format!("{} {}", base_cmd_str, trimmed)
       }
   }
   ```
