---
type: C4 Container
title: Game UI
status: stable
groma:
  id: game-ui
  parent: aurakaraoke
  technology: React 19, TypeScript, Tailwind CSS
description: React interface shown in the Tauri webview.
---

Renders every screen and the note highway on an HTML5 canvas, and turns controller, keyboard and mouse input into one set of semantic actions and 2D focus movement. It has no audio or file access of its own: all of that goes through generated IPC bindings to the Native app. New screens use the After Hours design system; the older screens still have their legacy look and are being migrated.
