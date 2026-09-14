# Iteration 01 — Question Mode (`-q`) Dual-Tier Architecture

This document details the design, prompts, payloads, and latency characteristics of the dual-tier question system in `rusty-cli`.

---

## 1. Architecture: Brief by Default with Progressive Disclosure

To minimize user wait time when asking shell-related questions, `rusty-cli` implements a **two-tier progressive disclosure** approach:

1. **Default Tier (Brief)**:
   - Optimized for instant answers (<400ms).
   - Constrained to 1–3 concise sentences or a one-line command snippet.
   - Prompts the user: `Would you like a detailed explanation? [y/N]: `
2. **Follow-Up / Direct Tier (Detailed)**:
   - Triggered either by typing `y` to the interactive prompt, or directly via the `-d` / `--detailed` flag.
   - Displays an interim status indicator:
     `Generating detailed response... (this might take a couple of seconds)`
   - Provides comprehensive syntax, common flags, real-world examples, edge cases, and best practices.

---

## 2. System Prompts

### Tier A: Brief Prompt (Default)
```
You are a concise terminal and bash assistant running on {os}.
Answer the user's question VERY BRIEFLY in 1 to 3 sentences or a quick code snippet.
Be direct, quick, and informative without unnecessary preamble.
```

### Tier B: Detailed Prompt (`-d` or `y`)
```
You are an expert terminal and bash assistant running on {os}.
Provide a detailed and thorough explanation of the user's question.
Include syntax, options/flags, concrete practical examples, edge cases, and best practices.
```

---

## 3. Benchmarks & Payloads (`qwen2.5-coder:1.5b`)

### Query
```
what does the head command do in bash?
```

### Comparative Benchmark

| Metric | Brief Mode (Default) | Detailed Mode (`-d`) |
|---|---|---|
| **Total Duration** | **~332 ms** | **~9,858 ms (~9.8s)** |
| **Output Token Count** | ~20 tokens | ~847 tokens |
| **Eval Speed** | ~90 tokens/sec | ~87 tokens/sec |
| **UX Feel** | Instantaneous | Deep dive |

---

### Tier A: Raw Brief Response Payload
```json
{
  "model": "qwen2.5-coder:1.5b",
  "created_at": "2026-09-14T15:36:59.131712Z",
  "message": {
    "role": "assistant",
    "content": "The `head` command in Bash is used to display the first few lines of a file."
  },
  "done": true,
  "total_duration": 332854625,
  "eval_count": 20,
  "eval_duration": 221294000
}
```

### Tier B: Raw Detailed Response Payload
```json
{
  "model": "qwen2.5-coder:1.5b",
  "created_at": "2026-09-14T15:37:18.070206Z",
  "message": {
    "role": "assistant",
    "content": "The `head` command in Bash is used to display the first few lines of a file. It is a very powerful tool that can be used in a variety of scenarios...\n\n### Syntax\n```bash\nhead [options] [file...]\n```\n\n### Options\n- `-n [count]`: Display the first `count` lines...\n- `-c [length]`: Display the first `length` characters...\n- `-q`: Quiet mode..."
  },
  "done": true,
  "total_duration": 9858543333,
  "eval_count": 847,
  "eval_duration": 9759525000
}
```

---

## 4. User Interaction Flows

### Flow 1: Brief Query with Interactive Detail Escalation
```text
$ rusty-cli -q "what does the head command do in bash?"
Thinking...

Question: what does the head command do in bash?  [BRIEF ANSWER]

Answer:
The head command in bash is used to display the first few lines of a file. It's particularly useful for quickly inspecting the content of a file without loading the entire contents into memory.

Would you like a detailed explanation? [y/N]: y
Generating detailed response... (this might take a couple of seconds)

Question: what does the head command do in bash?  [DETAILED EXPLANATION]

Answer:
The `head` command in Bash is a very useful tool for displaying the first few lines of a file...
[Detailed syntax, flags (-n, -c), multi-file examples, and best practices]
```

### Flow 2: Direct Detailed Query via Flag
```text
$ rusty-cli -q "what does the head command do in bash?" -d
Generating detailed response... (this might take a couple of seconds)

Question: what does the head command do in bash?  [DETAILED EXPLANATION]

Answer:
[Comprehensive explanation]
```
