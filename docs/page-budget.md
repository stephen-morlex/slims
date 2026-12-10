# First-paint page budget

Dec 10, 2026

Each signed-in page may download at most 200 KB gzipped before first paint (B1.12, checked by `npm run build && npm run budget`). By B5.6 every page sat between 195 and 199 KB, so any new page or sidebar item risked breaking the budget.

## What was in the way

| Part of every signed-in page | Gzipped |
| --- | --- |
| `app.js`: React DOM, Inertia and its form validation | 105.8 KB |
| Popup layer of `@ui-sdk` (positioning, focus, dismissal) | 27.1 KB |
| `@ui-sdk` kernel and the class-name merger | 23.2 KB |
| Stylesheet | 16.2 KB |
| Layout, sidebar and icons | 11.1 KB |

The popup layer was there for one reason: the sidebar's menu buttons imported the tooltip. Those tooltips show only when a sidebar collapses to icons. Ours slides out of view (`collapsible="offcanvas"`), so they could never be seen.

## The change

- `SidebarMenuButton` loads its tooltip (`sidebar-menu-tooltip.tsx`) only when the sidebar is collapsed on a wide screen.
- `NavMain` no longer passes tooltips. If the sidebar ever switches to `collapsible="icon"`, pass `tooltip` again and it will load when needed.

The largest signed-in page went from 198.9 KB to 172.0 KB. The user and language menus still use the popup layer, but they already load after first paint, so this moves about 27 KB off the first paint rather than off the visit as a whole.

## Looked at and left alone

- **Navigation from a server-shared list.** A sidebar item costs about 0.1 KB, nearly all of it the icon, which the browser needs either way.
- **Translations.** The server sends only the current language with the page props. They are not in the bundle, and the budget does not count them.
- **`app.js`.** It holds only React, Inertia and their dependencies; pages are already split out.

## Adding pages

Compare `npm run budget` before and after. Load anything that opens a popup (select, dropdown menu, dialog, sheet, tooltip) with `lazy()`: importing one directly brings the 27 KB popup layer back into first paint.
