import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createElement, useState } from "react";
import { ProductPhotoViewer } from "@/components/product-photo-viewer";

vi.mock("next/image", () => ({
  default: (props: Record<string, unknown>) => {
    const rest = { ...props };
    delete rest.fill;
    delete rest.unoptimized;
    return createElement("img", rest);
  },
}));

function Viewer({ images = ["/one.jpg", "/two.jpg"] }: { images?: string[] }) {
  const [index, setIndex] = useState(0);
  const [open, setOpen] = useState(true);
  return <ProductPhotoViewer images={images} selectedIndex={index} onSelect={setIndex}
    name="Cotton kurta" open={open} onOpenChange={setOpen} />;
}

it("pinches and pans without changing photos, then swipes after resetting zoom", async () => {
  render(<Viewer />);
  const viewport = screen.getByRole("group", { name: "Zoomable product photo" });
  vi.spyOn(viewport, "getBoundingClientRect").mockReturnValue({ x: 0, y: 0, left: 0, top: 0, right: 300, bottom: 400, width: 300, height: 400, toJSON: () => ({}) });
  const image = within(viewport).getByRole("img");
  const point = (clientX: number, clientY = 200) => ({ clientX, clientY });
  fireEvent.touchStart(viewport, { touches: [point(100), point(200)], changedTouches: [point(100), point(200)] });
  fireEvent.touchMove(viewport, { touches: [point(50), point(250)], changedTouches: [point(50), point(250)] });
  expect(image.style.transform).toContain("scale(2)");
  fireEvent.touchEnd(viewport, { touches: [], changedTouches: [point(50), point(250)] });
  fireEvent.touchStart(viewport, { touches: [point(150)], changedTouches: [point(150)] });
  fireEvent.touchMove(viewport, { touches: [point(210)], changedTouches: [point(210)] });
  expect(image.style.transform).toContain("translate(60px");
  fireEvent.touchEnd(viewport, { touches: [], changedTouches: [point(210)] });
  expect(image).toHaveAttribute("src", "/one.jpg");
  fireEvent.touchStart(viewport, { touches: [point(50), point(250)], changedTouches: [point(50), point(250)] });
  fireEvent.touchMove(viewport, { touches: [point(100), point(200)], changedTouches: [point(100), point(200)] });
  fireEvent.touchEnd(viewport, { touches: [], changedTouches: [point(100), point(200)] });
  expect(image.style.transform).toContain("scale(1)");
  fireEvent.touchStart(viewport, { touches: [point(200)], changedTouches: [point(200)] });
  fireEvent.touchMove(viewport, { touches: [point(100)], changedTouches: [point(100)] });
  expect(viewport.firstElementChild?.getAttribute("style")).toContain("-100px");
  fireEvent.touchEnd(viewport, { touches: [], changedTouches: [point(100)] });
  await waitFor(() => expect(screen.getByRole("img")).toHaveAttribute("src", "/two.jpg"));
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowLeft" });
  expect(screen.getByRole("img")).toHaveAttribute("src", "/one.jpg");
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

it("shows only the borderless close control and keeps double-click zoom available", () => {
  render(<Viewer images={["/one.jpg"]} />);
  expect(screen.getAllByRole("button")).toHaveLength(1);
  const close = screen.getByRole("button", { name: "Close photo viewer" });
  expect(close.className).not.toMatch(/\bborder\b/);
  expect(screen.getByRole("heading", { name: "Cotton kurta" })).toHaveClass("sr-only");
  expect(screen.queryByText(/Pinch or use/)).not.toBeInTheDocument();
  expect(screen.queryByText("1 / 1")).not.toBeInTheDocument();
  const image = screen.getByRole("img");
  fireEvent.doubleClick(screen.getByRole("group", { name: "Zoomable product photo" }));
  expect(image.style.transform).toContain("scale(2)");
  fireEvent.doubleClick(screen.getByRole("group", { name: "Zoomable product photo" }));
  expect(image.style.transform).toContain("scale(1)");
  fireEvent.click(close);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});
