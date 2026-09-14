# rusty-cli 🦀

> A fast, reliable Rust CLI that translates natural language requests into bash commands and answers shell questions using a local Ollama LLM.

## Features

- **Natural Language Translation (`-c`)**: Translates queries like *"find all rust files"* into accurate bash commands.
- **Strict JSON Schema Enforcement**: Communicates with Ollama using structured schema (`format`) constraints.
- **Safe Command Classification**:
  - **Read / Inspection Commands** (`ls`, `find`, `cat`, `grep`, `pwd`, `head`, `tail`, `wc`, `which`, `echo`): Automatically executed without manual prompts.
  - **Write / Mutation Commands** (`mkdir`, `touch`, `cp`, `mv`): Highlights state changes and prompts for interactive confirmation `[y/N]` unless overridden with `-x`.
- **Destructive Command Safeguards**: Restricts unmonitored commands (like `rm`, `sudo`, `dd`, `mkfs`) until dedicated multi-step safety checks are added in future versions.
- **Question / Explainer Mode (`-q`)**: Ask freeform questions about bash commands, arguments, or shell concepts in plain text.
- **Local & Private**: Powered by local Ollama models (`qwen2.5-coder:1.5b` by default).

---

## Prerequisites

- [Rust & Cargo](https://rustup.rs/) (edition 2021+)
- [Ollama](https://ollama.com/) running locally:
  ```bash
  ollama run qwen2.5-coder:1.5b
  ```

---

## Installation & Build

Build the project:
```bash
cargo build --release
```

Or install `rusty-cli` globally to your Cargo bin path:
```bash
cargo install --path .
```

---

## Usage

```
rusty-cli [OPTIONS]

Options:
  -c, --command <PROMPT>  Natural language prompt to translate into a bash command
  -q, --question <QUERY>  Ask a question about bash commands, flags, or shell concepts
  -d, --detailed          Request a detailed answer directly in question mode (-q)
  -x, --execute           Force execution of write/mutating commands without asking for confirmation
  -m, --model <MODEL>     Ollama model name [default: qwen2.5-coder:1.5b]
      --host <HOST>       Ollama host base URL [default: http://127.0.0.1:11434]
  -h, --help              Print help
  -V, --version           Print version
```

### Examples

#### 1. Translate & Run Safe Read Commands
```bash
rusty-cli -c "find all python files in this directory"
rusty-cli -c "count the lines of code in src/main.rs"
rusty-cli -c "search for fn main in the src folder"
```

#### 2. Translate Write Commands with Interactive Confirmation
```bash
rusty-cli -c "create a folder called backup"
# Output:
# Base Utility:  mkdir
# Classification: [WRITE / MUTATION]
# Generated Command: mkdir backup
# Explanation: Creates a new directory named 'backup'.
# Run this command? [y/N]:
```

#### 3. Force Execution of Write Commands
```bash
rusty-cli -c "create a folder called temp_build" -x
```

#### 4. Ask Shell & Command Questions
```bash
rusty-cli -q "what is the difference between grep and find?"
rusty-cli -q "what does chmod 755 do?"
```

---

## Model Behavior & Prompt Documentation

We maintain detailed records of prompts, JSON schemas, raw Ollama request/response payloads, and model edge cases in the [`docs/`](./docs) folder:
- [Docs Index & Methodology](./docs/README.md)
- [Iteration 01 (MVP Overview)](./docs/iteration_01_mvp/overview.md)
  - [Read / Safe Commands Evaluation](./docs/iteration_01_mvp/read_commands.md)
  - [Write / Mutating Commands Evaluation](./docs/iteration_01_mvp/write_commands.md)
  - [Safety Guardrails & Adversarial Analysis](./docs/iteration_01_mvp/safety_guardrails.md)
  - [Question Mode Evaluation](./docs/iteration_01_mvp/question_mode.md)
- [Iteration 02 (Terminal Formatting with Termimad)](./docs/iteration_02_terminal_formatting/overview.md)

---

## Roadmap

- [ ] Multi-turn command refinement
- [ ] Safe deletion manager (`rm` with trash bin fallback & dry-run previews)
- [ ] Direct shell integration / keybinding (`Ctrl+G` widget)
- [ ] Configuration file support (`~/.config/rusty-cli/config.toml`)
