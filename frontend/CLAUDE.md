# Frontend UI & Architecture Rules
- Always read and follow `frontend/design-system/MASTER.md` before creating or editing UI.
- Never write raw `<button>`, `<input>`, or hardcoded hex colors in page files; always use shared primitives in `frontend/src/components/ui/` and CSS variables in `frontend/src/styles/tokens.css`.
- Verify desktop (`1440px`) and mobile (`390px`) layouts have zero overlapping elements or extra scrollbars.

## Skills: which one to use
- `ui-ux-pro-max:ui-ux-pro-max`: for any change to what people see or use, such as layout, colours, type, forms, messages, loading, empty and error states, and accessibility. If it disagrees with `MASTER.md`, follow `MASTER.md`. Skip it for code with no visible effect.
- `superpowers:systematic-debugging`: for any bug, failing test or unexpected behaviour. Find the root cause before changing code. Check whether the fault is in `frontend/` or in the backend's reply.
- `superpowers:requesting-code-review`: for audits and reviews, and after a large change before handing it over. Reviewers only read; check their findings in the code before reporting or fixing them.

When more than one applies, use them in this order: find the cause, make the visible change, then review. For example, a broken checkout message needs `systematic-debugging` first, then `ui-ux-pro-max`.
