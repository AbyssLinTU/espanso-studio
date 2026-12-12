# Recipes

Each recipe lists how to build the macro in the app and the exact YAML the app writes. The YAML blocks were produced with the app's own serializer (`EspansoService.stringifyYaml`). The file also gets a top-level `matches:` key; each block below shows one or two entries in context.

Variable names shown are the ones the Quick mode buttons generate, or names you can type yourself in the variable card.

## 1. Plain text shortcut

Quick mode. Trigger `:email`, replacement `me@example.com`.

```yaml
matches:
  - trigger: :email
    replace: me@example.com
```

## 2. Multi-line signature

Quick mode. Trigger `:sig`. Type the replacement on several lines. Multi-line text is written as a literal block.

```yaml
matches:
  - trigger: :sig
    replace: |-
      Best regards,
      Jane Doe
      Senior Engineer
```

## 3. Today's date

Quick mode. Trigger `:today`. Click [D] Date, rename the variable to `today`, and set the format string to `%d.%m.%Y`. Clear any extra text so the replacement is only `{{today}}`.

```yaml
matches:
  - trigger: :today
    replace: "{{today}}"
    vars:
      - name: today
        type: date
        params:
          format: "%d.%m.%Y"
```

## 4. Date and time stamp with a shell value

Quick mode. Trigger `:stamp`. Type "Report ", click [D] Date, type " by ", click [$] Shell. Rename the variables to `d` and `who`, set the date format `%Y-%m-%d %H:%M` and the command `whoami`. Insert buttons append at the end, so build the text left to right.

```yaml
matches:
  - trigger: :stamp
    replace: Report {{d}} by {{who}}
    vars:
      - name: d
        type: date
        params:
          format: "%Y-%m-%d %H:%M"
      - name: who
        type: shell
        params:
          cmd: whoami
```

## 5. Quote the clipboard

Quick mode. Trigger `:quote`. Type "> " then click [C] Clipboard.

```yaml
matches:
  - trigger: :quote
    replace: "> {{clipboard}}"
    vars:
      - name: clipboard
        type: clipboard
        params: {}
```

## 6. Markdown link from the clipboard

Quick mode. Trigger `:md`. Type `[`, click [C] Clipboard, then type `](https://example.com)`. Typing text before a button is fine because the button appends after what you typed.

```yaml
matches:
  - trigger: :md
    replace: "[{{clipboard}}](https://example.com)"
    vars:
      - name: clipboard
        type: clipboard
        params: {}
```

## 7. Random greeting

Quick mode. Trigger `:greet`. Click [?] Random, then type ", friend". In the variable card set choices to `Hello, Hi, Hey`. The comma string is written as a list.

```yaml
matches:
  - trigger: :greet
    replace: "{{random}}, friend"
    vars:
      - name: random
        type: random
        params:
          choices:
            - Hello
            - Hi
            - Hey
```

## 8. Form with several fields

Quick mode. Trigger `:mail`. Click [F] Form (it inserts `{{form.value}}`), then edit the text to `Hi {{form.name}},` followed by a blank line and `{{form.body}}`. Note that the text edit replaces `{{form.value}}`, and the variable card remains because the base name `form` is still used. In the form card set the layout to `Name: [[name]] Message: [[body]]`. The layout field is a single-line input, so all fields go on one line.

```yaml
matches:
  - trigger: :mail
    replace: |-
      Hi {{form.name}},

      {{form.body}}
    vars:
      - name: form
        type: form
        params:
          layout: "Name: [[name]] Message: [[body]]"
```

A single-field form is simpler. With layout `Your name: [[value]]`:

```yaml
matches:
  - trigger: :hello
    replace: Hello {{form.value}}
    vars:
      - name: form
        type: form
        params:
          layout: "Your name: [[value]]"
```

## 9. Python script

Quick mode. Trigger `:py`. Click [#] Python, rename the variable to `python` if you like, and set the command to `python "C:/scripts/hello.py"`. In Blueprint mode use a Python Script node with the path.

```yaml
matches:
  - trigger: :py
    replace: "{{python}}"
    vars:
      - name: python
        type: shell
        params:
          cmd: python "C:/scripts/hello.py"
```

## 10. Whole-word abbreviation that keeps capitalization

Quick mode. Trigger `btw`, replacement `by the way`. Switch on Word and Prop in the header.

```yaml
matches:
  - trigger: btw
    replace: by the way
    word: true
    propagate_case: true
```

## 11. Case-sensitive trigger

Quick mode. Trigger `:ty`, replacement `Thanks!`. Switch on Word and Case.

```yaml
matches:
  - trigger: :ty
    replace: Thanks!
    word: true
    case_sensitive: true
```

## 12. Reply template combining several variable types

Blueprint mode. Build the chain trigger, Text Output ("Hi "), Form Input (name `form`, layout `Name: [[value]]`), Text Output (",\n\nThanks for your message about "), Clipboard (name `topic`), Text Output (".\n\n"), Concat (name `sig`, string `Best, Jane`). Set the trigger keyword `:reply` in the trigger node Properties. The Text Output boxes accept real line breaks.

```yaml
matches:
  - trigger: :reply
    replace: |-
      Hi {{form.value}},

      Thanks for your message about {{topic}}.

      {{sig}}
    vars:
      - name: form
        type: form
        params:
          layout: "Name: [[value]]"
      - name: topic
        type: clipboard
        params: {}
      - name: sig
        type: echo
        params:
          echo: Best, Jane
```

## Notes on all recipes

- The macro is inserted at the top of the file's match list when new.
- Saving rewrites the whole file, so unrelated content in the same file is subject to the limits in [known-issues.md](known-issues.md).
- Trigger quoting in YAML is chosen by the `yaml` library. A trigger like `:email` is valid unquoted.
