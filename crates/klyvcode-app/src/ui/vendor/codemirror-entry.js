// Pacchetto CodeMirror 6 per KlyvCode (licenza MIT): un solo file, oggetto globale «CM».
import {EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection, dropCursor, rectangularSelection, crosshairCursor, highlightSpecialChars, gutter, GutterMarker, Decoration} from "@codemirror/view";
import {EditorState, Compartment, StateField, StateEffect, RangeSetBuilder, EditorSelection, Transaction} from "@codemirror/state";
import {defaultKeymap, history, historyKeymap, indentWithTab, undo, redo} from "@codemirror/commands";
import {highlightSelectionMatches} from "@codemirror/search";
import {foldGutter, foldKeymap, foldCode, unfoldCode, foldAll, unfoldAll, indentOnInput, bracketMatching, syntaxHighlighting, defaultHighlightStyle, indentUnit, HighlightStyle} from "@codemirror/language";
import {closeBrackets, closeBracketsKeymap} from "@codemirror/autocomplete";
import {tags} from "@lezer/highlight";
import {oneDarkHighlightStyle} from "@codemirror/theme-one-dark";
import {python} from "@codemirror/lang-python";
import {javascript} from "@codemirror/lang-javascript";
import {rust} from "@codemirror/lang-rust";
import {cpp} from "@codemirror/lang-cpp";
import {java} from "@codemirror/lang-java";
import {go} from "@codemirror/lang-go";
import {php} from "@codemirror/lang-php";
import {html} from "@codemirror/lang-html";
import {css} from "@codemirror/lang-css";
import {json} from "@codemirror/lang-json";
import {sql} from "@codemirror/lang-sql";
import {markdown} from "@codemirror/lang-markdown";
import {xml} from "@codemirror/lang-xml";
const languages = {
  py: () => python(), pyw: () => python(),
  js: () => javascript(), mjs: () => javascript(), cjs: () => javascript(), jsx: () => javascript({jsx: true}),
  ts: () => javascript({typescript: true}), tsx: () => javascript({typescript: true, jsx: true}),
  rs: () => rust(), c: () => cpp(), h: () => cpp(), cpp: () => cpp(), cc: () => cpp(), cxx: () => cpp(), hpp: () => cpp(),
  java: () => java(), go: () => go(), php: () => php(), html: () => html(), htm: () => html(), vue: () => html(),
  css: () => css(), scss: () => css(), json: () => json(), sql: () => sql(), md: () => markdown(),
  xml: () => xml(), svg: () => xml(), xaml: () => xml(), csproj: () => xml(), vbproj: () => xml(),
};
window.CM = {EditorView, EditorState, Transaction, Compartment, StateField, StateEffect, RangeSetBuilder, EditorSelection, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection, dropCursor, rectangularSelection, crosshairCursor, highlightSpecialChars, gutter, GutterMarker, Decoration, defaultKeymap, history, historyKeymap, indentWithTab, undo, redo, highlightSelectionMatches, foldGutter, foldKeymap, foldCode, unfoldCode, foldAll, unfoldAll, indentOnInput, bracketMatching, syntaxHighlighting, defaultHighlightStyle, indentUnit, HighlightStyle, closeBrackets, closeBracketsKeymap, tags, oneDarkHighlightStyle, languages};
