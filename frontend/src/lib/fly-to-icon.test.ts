import { flyToIcon } from "@/lib/fly-to-icon";

const rect = (left: number, top: number, width: number, height: number) =>
  ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top }) as DOMRect;
const flying = () => document.querySelector<HTMLElement>("[data-flying-photo]");
const animate = vi.fn();

function setup({ reducedMotion = false, photoTop = 100 } = {}) {
  vi.stubGlobal("matchMedia", () => ({ matches: reducedMotion }));
  document.body.innerHTML = `
    <a data-fly-target="bag" id="hidden"></a><a data-fly-target="bag" id="shown"></a>
    <div id="photo"><img src="/saree.jpg" alt="Saree"></div><button id="add"></button>`;
  const get = (id: string) => document.getElementById(id)!;
  get("hidden").getBoundingClientRect = () => rect(0, 0, 0, 0);
  get("shown").getBoundingClientRect = () => rect(340, 50, 40, 40);
  get("photo").getBoundingClientRect = () => rect(90, photoTop, 200, 300);
  get("add").getBoundingClientRect = () => rect(70, 700, 300, 48);
  return get;
}

beforeEach(() => {
  animate.mockReset().mockImplementation(() => ({ finished: Promise.resolve() }));
  HTMLElement.prototype.animate = animate as never;
});
afterEach(() => {
  vi.unstubAllGlobals();
  delete (HTMLElement.prototype as Partial<HTMLElement>).animate;
  document.body.innerHTML = "";
});

it("flies a hidden copy to the visible icon, then removes it and bumps the icon", async () => {
  const get = setup();
  flyToIcon("bag", get("photo"), get("add"));
  expect(flying()).toHaveAttribute("aria-hidden", "true");
  // Photo centre (190, 250) to icon centre (360, 70).
  expect(animate.mock.calls[0][0][1].transform).toBe("translateX(170px)");
  expect(animate.mock.calls[1][0][1].transform).toBe("translateY(-180px)");
  await vi.waitFor(() => expect(flying()).toBeNull());
  expect(animate.mock.contexts.at(-1)).toBe(get("shown"));
});

it("starts from the pressed button when the photo is scrolled away", () => {
  const get = setup({ photoTop: -900 });
  flyToIcon("bag", get("photo"), get("add"));
  expect(flying()?.style.width).toBe("72px");
  expect(animate.mock.calls[0][0][1].transform).toBe("translateX(140px)");
});

it("does nothing for reduced motion or a missing icon", () => {
  const get = setup({ reducedMotion: true });
  flyToIcon("bag", get("photo"));
  expect(flying()).toBeNull();
  setup();
  flyToIcon("wishlist", document.getElementById("photo"));
  expect(flying()).toBeNull();
});
