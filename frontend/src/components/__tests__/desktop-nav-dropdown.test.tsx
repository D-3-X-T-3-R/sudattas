import { fireEvent, render, screen } from "@testing-library/react";
import { DesktopNavDropdown } from "@/components/desktop-nav-dropdown";
import { consumePendingHomeMood } from "@/hooks/use-scroll-to";

vi.mock("@tanstack/react-query", () => ({
  useQuery: () => ({
    isPending: false, isError: false,
    data: { categories: [{ categoryId: "1", name: "Kurtas & Sets" }], moods: [{ moodId: "9", moodName: "Festive" }] },
  }),
}));

it("opens on hover, links to categories, and restores trigger focus on Escape", () => {
  render(<DesktopNavDropdown kind="categories" navigate={vi.fn()} />);
  const trigger = screen.getByRole("button", { name: "Categories" });
  expect(trigger).toHaveAttribute("aria-expanded", "false");
  fireEvent.pointerOver(trigger, { pointerType: "mouse" });
  const link = screen.getByRole("link", { name: "Kurtas & Sets" });
  expect(link).toHaveAttribute("href", "/collections/kurtas-sets");
  link.focus();
  fireEvent.keyDown(link, { key: "Escape" });
  expect(trigger).toHaveAttribute("aria-expanded", "false");
  expect(trigger).toHaveFocus();
});

it("opens on a tap without treating touch entry as hover", () => {
  render(<DesktopNavDropdown kind="categories" navigate={vi.fn()} />);
  const trigger = screen.getByRole("button", { name: "Categories" });
  fireEvent.pointerOver(trigger, { pointerType: "touch" });
  expect(trigger).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(trigger);
  expect(trigger).toHaveAttribute("aria-expanded", "true");
});

it("queues the selected mood, navigates to shop, and closes", () => {
  const navigate = vi.fn();
  render(<DesktopNavDropdown kind="moods" navigate={navigate} />);
  const trigger = screen.getByRole("button", { name: "Moods" });
  fireEvent.click(trigger);
  fireEvent.click(screen.getByRole("button", { name: "Festive" }));
  expect(consumePendingHomeMood()).toBe("9");
  expect(navigate).toHaveBeenCalledWith("shop");
  expect(trigger).toHaveAttribute("aria-expanded", "false");
});

it("dismisses on outside pointer interaction", () => {
  render(<DesktopNavDropdown kind="categories" navigate={vi.fn()} />);
  const trigger = screen.getByRole("button", { name: "Categories" });
  fireEvent.click(trigger);
  fireEvent.pointerDown(document.body);
  expect(trigger).toHaveAttribute("aria-expanded", "false");
});
