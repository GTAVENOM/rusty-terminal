# rusty-cli 🦀

> A fast, reliable Rust CLI and interactive shell that translates natural language requests into safe bash commands, explains commands and flags, and answers shell questions using a local Ollama LLM.

## Features

- **Interactive REPL Shell**: Launch with `rusty-cli` (no arguments in a TTY) or `rusty-cli -i` for a full interactive session featuring:
  - Dynamic prompt with current working directory and Git branch context (`git_cwd` style).
  - Fish-style inline ghost suggestions from history (press `→` to accept) and real-time syntax highlighting.
  - Tab completion for `@path{...}` entity targets and filesystem paths.
  - Persistent command history stored at `~/.rusty_history`.
  - Direct shell passthrough (`!<cmd>` or `$ <cmd>`) bypassing the LLM (e.g., `!git status`, `!cargo test`).
- **Explain Mode (`-e`, `--explain`, or `explain <cmd>`)**: Breaks down a natural language prompt or shell command and its flags without executing it.
- **Semantic Action IR**: Translates natural language into structured semantic parameters instead of raw shell strings, avoiding quoting and flag errors.
- **Dynamic Command Registry**: A single source of truth defining supported commands (`list`, `find`, `grep`, `cat`, `pwd`, `change_directory`, `mkdir`, `touch`, `copy`, `move`, `remove`, `chmod`, `git`), parameters, semantic defaults, and capability policies.
- **Deterministic Inference & Strict JSON Schema Generation**: Uses `temperature = 0.0` for command translation (and `0.7` for `-q` question mode) with discriminated `anyOf` JSON schemas (`additionalProperties: false`) so Ollama only emits valid parameters for the chosen action.
- **Structured Process Invocation & Safety Guardrails**:
  - Executes processes directly via `std::process::Command::new(executable).args(argv)` (zero `sh -c` shell interpolation).
  - Interactive confirmation for write/mutating commands (override with `-x` / `--execute`), `--dry-run` preview mode, and root path safeguards.
  - Automatic smart terminal pagination for long output (disable with `--no-pager`).
  - First-class `unsupported` and `clarify` outcomes for out-of-bounds or ambiguous requests.
- **Persistent Configuration & Aliases**: TOML configuration at `~/.config/rusty/config.toml` (or `~/.rusty_config.toml`) with custom aliases (defaults: `ll`, `st`, `gl`) and execution timing badges.
- **Terminal Markdown Formatting**: Powered by `termimad` for clean ANSI-styled output in question (`-q`) and explain (`-e`) modes.

---

## Prerequisites

- [Rust & Cargo](https://rustup.rs/) (edition 2021+)
- [Ollama](https://ollama.com/) running locally:
  ```bash
  ollama run qwen2.5-coder:7b
  ```

---

## Installation & Build

Build the release binary:
```bash
cargo build --release
```

Install `rusty-cli` to your Cargo bin path:
```bash
cargo install --path .
```

Or use the one-step system-wide installer (builds the binary and installs shell completions):
```bash
./install.sh
# Equivalent to: cargo run --release -- --install
```

### Shell Completions

Install completions automatically for your current shell (`zsh` or `bash`):
```bash
rusty-cli --install-completions
```

Or print a completion script to stdout (`bash`, `zsh`, `fish`, `powershell`, `elvish`):
```bash
rusty-cli --completions zsh
```

---

## Usage

```
rusty-cli [OPTIONS] [PROMPT]...

Options:
  -c, --command <PROMPT>     Natural language prompt to translate into a bash command
  -q, --question <QUERY>     Ask a question about bash commands, flags, or shell concepts
  -d, --detailed             Request a detailed answer directly in question mode (-q)
  -x, --execute              Force execution of write/mutating commands without asking for confirmation
  -e, --explain <PROMPT>     Explain a prompt or command and its flags without running it immediately
  -m, --model <MODEL>        Ollama model name (overrides config file default)
      --host <HOST>          Ollama host base URL (overrides config file endpoint)
      --temperature <TEMP>   Explicit inference temperature override (default: 0.0 for -c, 0.7 for -q)
      --init-config          Initialize default configuration file at ~/.config/rusty/config.toml
      --show-config          Print current resolved configuration
  -v, --verbose              Enable verbose diagnostic trace logging (shows full transformation pipeline)
  -i, --interactive          Launch interactive shell session with tab completion for @path{} and file paths
      --no-pager             Disable automatic terminal pagination for long command output
      --dry-run              Preview the semantic action and execution target without running it
      --completions <SHELL>  Generate shell completion script to stdout (bash, zsh, fish, powershell, elvish)
      --install-completions  Automatically install shell completion for current shell (zsh or bash)
      --install              Compile and install the latest rusty-cli binary and shell completions system-wide
  -h, --help                 Print help
  -V, --version              Print version
```

### Examples

#### 1. Interactive REPL Mode
```bash
rusty-cli        # Starts interactive mode when run in a terminal
rusty-cli -i     # Explicit interactive mode
```
Inside the REPL:
- Type natural language prompts directly (or pass positional arguments: `rusty-cli find all rust files`).
- Use `@path{src}` for explicit path targeting with tab completion.
- Use `!<cmd>` or `$ <cmd>` for direct shell passthrough (e.g., `!git status`).
- Use `explain <prompt or command>` to inspect a command and its flags without running it.
- Type `help` to list all registered capabilities and configured aliases, `clear` to clear the screen, or `exit` / `quit` (`Ctrl+D`) to leave.

#### 2. Translate & Run Safe Read Commands
```bash
rusty-cli -c "find all python files in this directory"
rusty-cli -c "list all files sorted by size"
rusty-cli -c "search for fn main in the src folder"
```

#### 3. Translate Write Commands with Interactive Confirmation
```bash
rusty-cli -c "create a folder called backup"
# Prompts for confirmation [y/N] before running mutating commands
```

#### 4. Force Execution or Preview with Dry-Run
```bash
rusty-cli -c "create a folder called temp_build" -x
rusty-cli -c "delete all .log files in tmp" --dry-run
```

#### 5. Explain Commands & Flags
```bash
rusty-cli -e "tar -czvf archive.tar.gz src"
rusty-cli explain "find all rust files larger than 1MB"
```

#### 6. Ask Shell & Command Questions
```bash
rusty-cli -q "what is the difference between grep and find?"
rusty-cli -q "what does chmod 755 do?" -d
```

---

## Configuration

Generate a default configuration file at `~/.config/rusty/config.toml` (also supports `~/.rusty_config.toml`):
```bash
rusty-cli --init-config
rusty-cli --show-config
```

Default configuration structure:
```toml
[model]
default = "qwen2.5-coder:7b"
endpoint = "http://127.0.0.1:11434"
# temperature = 0.0

[repl]
prompt_style = "git_cwd"
show_timings = true
pager = true
auto_confirm = false

[aliases]
ll = "list all files including hidden ones with sizes and details"
st = "!git status"
gl = "!git log --oneline -n 10"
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
- [Iteration 03 (Dynamic Command Registry & Semantic Action Architecture)](./docs/iteration_03_command_registry/overview.md)
- [Iteration 04 (Deterministic Inference, Spec Examples & Entities)](./docs/iteration_04_deterministic_inference/overview.md)

---

## Roadmap

- [x] Configuration file support (`~/.config/rusty/config.toml`)
- [x] Interactive REPL with persistent history, ghost hints, syntax highlighting, and shell passthrough
- [x] Explain mode (`-e` / `--explain`)
- [ ] Multi-turn command refinement
- [ ] Safe deletion manager (`rm` with trash bin fallback)
- [ ] Direct shell integration / keybinding (`Ctrl+G` widget)
