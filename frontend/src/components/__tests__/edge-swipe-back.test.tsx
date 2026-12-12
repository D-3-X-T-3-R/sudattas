import { fireEvent, render, screen } from "@testing-library/react";
import { EdgeSwipeBack } from "@/components/edge-swipe-back";

const { back } = vi.hoisted(() => ({ back: vi.fn() }));
vi.mock("next/navigation", () => ({
  usePathname: () => "/imtheboss/products",
  useRouter: () => ({ back }),
}));

it("only navigates back for a leftward swipe from the right edge outside controls", () => {
  const previousHistoryState = history.state;
  history.replaceState({ sudattasSameSiteBack: true }, "");
  try {
    render(<><EdgeSwipeBack /><main data-testid="page"><input aria-label="Product name" /></main></>);
    const page = screen.getByTestId("page");
    const edge = document.documentElement.clientWidth;
    const swipe = (target: Element, startX: number, endX: number, endY = 80) => {
      fireEvent.touchStart(target, { touches: [{ identifier: 1, clientX: startX, clientY: 80 }] });
      fireEvent.touchEnd(target, { changedTouches: [{ identifier: 1, clientX: endX, clientY: endY }] });
    };
    swipe(page, edge - 100, edge - 220);
    swipe(page, edge - 10, edge - 120, 200);
    swipe(screen.getByRole("textbox"), edge - 10, edge - 120);
    expect(back).not.toHaveBeenCalled();
    swipe(page, edge - 10, edge - 120);
    expect(back).toHaveBeenCalledOnce();
  } finally {
    history.replaceState(previousHistoryState, "");
  }
});
