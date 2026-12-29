# Frontend UI & Architecture Rules
- Always read and follow `frontend/design-system/MASTER.md` before creating or editing UI.
- Never write raw `<button>`, `<input>`, or hardcoded hex colors in page files; always use shared primitives in `frontend/src/components/ui/` and CSS variables in `frontend/src/styles/tokens.css`.
- Verify desktop (`1440px`) and mobile (`390px`) layouts have zero overlapping elements or extra scrollbars.
