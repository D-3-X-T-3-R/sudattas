import { fireEvent, render, screen } from "@testing-library/react";
import { ButtonPressFeedback } from "@/components/button-press-feedback";

it("animates pressed buttons but leaves opted-out photos still", () => {
  const animate = vi.fn(() => ({ cancel: vi.fn() }) as unknown as Animation);
  render(<><ButtonPressFeedback /><button>Add to bag</button><button data-no-button-press>Photo</button></>);
  for (const button of screen.getAllByRole("button")) button.animate = animate;
  // A click without a pointer (detail 0) uses the same path as a press.
  fireEvent.click(screen.getByRole("button", { name: "Photo" }));
  expect(animate).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Add to bag" }));
  expect(animate).toHaveBeenCalledTimes(1);
});
