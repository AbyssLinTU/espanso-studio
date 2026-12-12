# Assistant

The Assistant is a chat view that answers questions about Espanso and drafts macros. It works with any OpenAI-compatible chat completions endpoint that you configure in Settings. It is available from the Assistant entry in the icon sidebar. Provider settings, keys and the search index are managed in the Settings view (sidebar entry "Settings").

## What it does

- Answers questions about Espanso in the language you write in, grounded in the documentation bundled with the app (the Markdown files of the docs folder). Replies list the source files that were used as chips under the message.
- Declines topics unrelated to Espanso and macros.
- Proposes a macro as a structured block. The app shows it as a card with an Apply button. The assistant never writes to your files itself.

## Setup

1. Open Settings and fill the Agent section.
   - Provider: one of OpenAI, Gemini, Anthropic, Ollama, OpenRouter, Custom. Choosing a preset fills the Base URL. Custom keeps the URL you typed.
   - Base URL: the root of an OpenAI-compatible API, for example `https://api.openai.com/v1`. The app appends `/chat/completions`.
   - Model: the model name as the provider expects it. Defaults: base URL `https://api.openai.com/v1`, model `gpt-4o-mini`.
   - API key: paste it and press "Save key". The key is optional for the Ollama and Custom presets and required for the others.
2. Press "Test connection". The app saves the settings first, then sends a tiny request ("Reply with the word ok.", at most 8 tokens) with a 20 second timeout. The result is shown next to the button.
3. Optional: fill the Embeddings section the same way (defaults: OpenAI preset, model `text-embedding-3-small`). The test sends the input "ping" to `/embeddings` and reports the vector size.
4. Open the Assistant and send a message.

Preset base URLs:

- OpenAI: `https://api.openai.com/v1`
- Gemini: `https://generativelanguage.googleapis.com/v1beta/openai`
- Anthropic: `https://api.anthropic.com/v1`
- Ollama: `http://localhost:11434/v1`
- OpenRouter: `https://openrouter.ai/api/v1`
- Custom: empty, you provide it.

Text fields (provider, base URL, model, the include-macros checkbox) are saved automatically about 600 ms after you stop typing, and also when you press Test connection or Rebuild. The settings file is `settings.json` in the application config directory.

### URL rules

- `https://` URLs are accepted for any host.
- Plain `http://` is accepted only for loopback hosts: `localhost`, `127.0.0.1` and `[::1]` (any loopback IP address). Any other plain http URL is refused with "Refusing to send an API key over plain http". This applies to the test, the index build, and chat.
- Other schemes are rejected. A trailing slash is removed.
- The Settings screen shows the note "Plain http sends your key unencrypted" under a non-localhost http URL; the backend refuses it regardless.

### Keys and the OS keychain

API keys are never written to `settings.json`. They are stored in the operating system keychain through the keyring library (service name `espanso-studio`, one entry named `agent` and one named `embeddings`): Secret Service on Linux, Keychain on macOS, Credential Manager on Windows. The Settings view only shows "Key saved" with Replace and Remove buttons; the key is never read back into the UI. Error messages returned to the UI have the key text replaced with `[hidden]`.

## Documentation index

The assistant searches a local index before every answer. The index lives in `assistant-index.sqlite` in the application data directory.

- Source: the Markdown files of the bundled docs folder. Each file is split by level 2 headings (code fences are respected) and long sections are cut into pieces of at most 3200 characters.
- Press "Rebuild" in the Index section to build or refresh it. Without a press, the index is built automatically on the first question if the index file does not exist yet.
- Rebuilding is incremental: unchanged pieces are kept (matched by a SHA-256 hash), removed ones are deleted, and only new pieces are sent to the embeddings provider, in batches of 64.
- "Clear" deletes the index file.
- The status line shows the number of chunks, how many are embedded, the embedding model, the update time, and "keyword search only" when no vectors exist.
- If you change the embeddings model or base URL, Settings asks you to confirm the rebuild ("The embedding model changed since the last build. The index will be rebuilt from scratch."). Old vectors are dropped and re-created for the new model. If the stored vector size and a new response ever disagree, the build fails with "Embedding dimension changed from X to Y. Rebuild the index."; use Clear and then Rebuild.

### Include my macros

The checkbox "Include my macros" adds your macros (trigger and replacement text of the macros currently loaded in the app) to the index under the source name "my macros". The macros are added on the next Rebuild and are removed from the index on the next Rebuild with the checkbox off. The automatic first build never includes macros. Only trigger and replacement are indexed, not variables.

### Search

Each question runs a hybrid search and the top 5 pieces are placed in the system prompt.

- Keyword search: SQLite FTS5 with bm25 ranking over the question's words (words of at least 2 characters, up to 24).
- Vector search: used only when the index has vectors, the current embeddings model and base URL match the ones the index was built with, and a key is available (or the preset is Ollama or Custom). The question is embedded with a 6 second timeout. If that fails, the search silently falls back to keywords.
- The two ranked lists (20 candidates each) are merged with Reciprocal Rank Fusion.

The embeddings key is optional. Without it, no vectors are built and search uses keywords only.

## Chat

- Enter sends, Shift+Enter inserts a new line. "New chat" clears the conversation (disabled while a reply is streaming). The conversation is kept in memory only; it is lost when you close the app.
- The last 12 messages are sent as history with each question.
- Replies stream in as they are generated. "Thinking..." shows until the first text arrives.
- Stop (the square button while a reply streams) cancels the request. A cancelled reply keeps the text received so far and shows no error.
- Errors appear under the message in red. Common ones: no API key ("No API key is set for the agent. Add it in Settings."), HTTP errors with a hint (401 and 403 check the key, 404 check URL and model, 429 rate limit or quota), "The response was cut off", and the provider not responding for 90 seconds.
- A yellow banner with "Open Settings" appears when the agent has no key and the preset needs one. A hint "Documentation index is empty. Open Settings and press Rebuild." appears after an answer without sources when the index has no chunks.

## Proposals and Apply

When the assistant proposes a macro it ends the message with one fenced `json` block with these fields: `trigger`, `replace`, `triggerOptions` (`word`, `case`, `prop_case`, all booleans) and `variables` (each with `name`, `type` and `params`). Variable types accepted: date, shell, clipboard, form, random, script, echo. Params are coerced to strings (numbers and booleans become text, a list of strings is joined with commas).

After the reply has finished streaming, the app reads the last valid block and shows a "Proposed macro" card with trigger, enabled options, replacement and variables. The block is also still shown in the message text.

- A block that is invalid (missing trigger or replacement, unknown variable type, duplicate variable names, bad option types) shows "The proposed macro could not be read, ask the assistant to fix the format".
- Apply does not save anything. It opens the editor in Quick mode as a new macro with the fields filled in. Review it, then save as usual (see [user-guide.md](user-guide.md)).

### Shell and script warning

If a proposal contains a variable of type shell or script, the card shows the warning "This macro runs a shell command or script on your computer. Review it before saving." The assistant is also instructed to warn about this in its text. Read the command before saving; a saved macro with such a variable runs when it expands.

## Privacy

Nothing is sent until you configure a provider and use a feature that needs it. What leaves your computer:

- To the agent provider: your questions, the last 12 messages of the conversation, the system prompt, and the documentation excerpts found for your question (up to 5). If "Include my macros" is on and the index was rebuilt that way, excerpts can contain your macro triggers and replacement text, and those excerpts are sent as well.
- To the embeddings provider (if configured): the text of the documentation pieces and, if enabled, your macros during Rebuild, and each question you ask (to embed the query).
- The Test connection buttons send the fixed test inputs described above.

The providers apply their own retention and training policies. With Ollama or another local server on loopback, the data stays on your machine. The local index file and the settings file are stored unencrypted in the application directories; keys are only in the OS keychain.
