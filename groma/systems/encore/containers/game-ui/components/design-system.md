---
type: C4 Component
title: After Hours design system
status: stable
groma:
  id: design-system
  parent: game-ui
  code:
    - scanner: typescript
      file: apps/desktop/src/design-system/index.ts
    - scanner: typescript
      file: apps/desktop/src/design-system/lib.ts
    - scanner: react
      file: apps/desktop/src/design-system/components/actions.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/actions.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/input.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/input.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/controls.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/controls.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/foundations.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/foundations.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/in-song.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/in-song.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/layout.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/layout.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/navigation.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/navigation.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/people.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/people.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/songs.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/songs.tsx
    - scanner: react
      file: apps/desktop/src/design-system/components/surfaces.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/components/surfaces.tsx
    - scanner: react
      file: apps/desktop/src/design-system/InputDevice.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/InputDevice.tsx
      symbol: InputDeviceProvider
    - scanner: react
      file: apps/desktop/src/design-system/Gallery.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/Gallery.tsx
      symbol: Gallery
    - scanner: react
      file: apps/desktop/src/design-system/FocusGalleryTest.tsx
    - scanner: typescript
      file: apps/desktop/src/design-system/FocusGalleryTest.tsx
      symbol: FocusGalleryTest
  technology: React, Tailwind CSS
description: UI kit for every new screen.
---

Design tokens and shared components, the Stage and Screen layout, and a development gallery. Re-exports focus helpers so screens get them from one place. Rules live in the UI/UX Guidelines document.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/design-system/components/navigation.tsx](../../../../../../apps/desktop/src/design-system/components/navigation.tsx) | [apps/desktop/src/shell/NewStageRouter.tsx](../../../../../../apps/desktop/src/shell/NewStageRouter.tsx) | Invokes supplied callback: onChange | react |

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [apps/desktop/src/design-system/index.ts](../../../../../../apps/desktop/src/design-system/index.ts) | [apps/desktop/src/focus/index.ts](../../../../../../apps/desktop/src/focus/index.ts) | Re-exports focus helpers | TypeScript re-export |
