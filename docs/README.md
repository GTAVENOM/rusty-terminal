# Rusty CLI — Model Behavior & Prompt Engineering Docs

This directory tracks the evolution of prompts, Ollama request/response payloads, model behavior, and edge cases across iterations and features of `rusty-cli`.

## Purpose
- **Analyze LLM Reliability**: Track how small, local models (e.g. `qwen2.5-coder:1.5b`) handle constrained JSON schemas and system prompts.
- **Document Edge Cases**: Keep a record of failure modes (e.g., omitting base commands, argument smuggling like `-exec rm`) and the solutions applied.
- **Benchmark Latency & Quality**: Compare prompt variations, token consumption, and response accuracy across features.

## Directory Structure

```
docs/
├── README.md                           # This index and evaluation guide
├── iteration_01_mvp/                   # MVP Release: Read/Write Classification & Ollama JSON Schema
│   ├── overview.md                     # System architecture, schemas, and summary of findings
│   ├── read_commands.md                # Safe/Read command generation (ls, find, grep)
│   ├── write_commands.md               # Mutating/Write command generation (mkdir, touch)
│   ├── safety_guardrails.md            # Destructive command defense & evasion analysis
│   └── question_mode.md                # Freeform terminal question answering (-q)
├── iteration_02_terminal_formatting/   # Iteration 02: Rich Terminal Markdown Formatting
│   └── overview.md                     # Termimad integration, skin design, and before/after comparisons
├── iteration_03_command_registry/      # Iteration 03: Dynamic Command Registry & Semantic Action Architecture
│   └── overview.md                     # ActionIR, CommandRegistry, parameter validation, and process execution
└── iteration_04_deterministic_inference/ # Iteration 04: Deterministic Inference, Spec Examples & Entities
    └── overview.md                     # Temperature 0, semantic descriptions, @path{} resolution, and diagnostics
```

## How to Record a New Feature or Iteration

When adding a new feature or experiment:
1. Create a new folder: `iteration_<number>_<feature_name>/`.
2. Include:
   - **System Prompt**: The exact prompt sent to Ollama.
   - **JSON Schema / Format**: The schema specification passed in the API call.
   - **User Input & Exact Payloads**: Request JSON and Raw Ollama Response JSON.
   - **Observations & Mitigations**: How the model behaved, unexpected hallucinations, and how client-side code handled it.
