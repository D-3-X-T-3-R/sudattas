import { act, fireEvent, render, screen } from "@testing-library/react";
import { FullBleedVideoSection } from "@/components/full-bleed-video-section";
import { COMPACT_VIEWPORT } from "@/lib/breakpoints";

let enterViewport: () => void;
let mobile: boolean;

beforeEach(() => {
  mobile = false;
  const matchMedia = window.matchMedia;
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    ...matchMedia(query),
    matches: query === COMPACT_VIEWPORT && mobile,
  }));
  vi.stubGlobal("IntersectionObserver", class {
    constructor(callback: (entries: { isIntersecting: boolean }[]) => void) {
      enterViewport = () => callback([{ isIntersecting: true }]);
    }
    observe() {}
    disconnect() {}
  });
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("resumes the same video element from its paused position", () => {
  const { container } = render(<FullBleedVideoSection src="/single.mp4" heading="Single video" />);
  expect(container.querySelector("video")).toBeNull();
  act(enterViewport);
  const video = container.querySelector("video")!;
  video.currentTime = 4;
  fireEvent.click(screen.getByRole("button", { name: "Pause video" }));
  expect(video.pause).toHaveBeenCalled();
  expect(container.querySelector("video")).toBe(video);
  fireEvent.click(screen.getByRole("button", { name: "Play video" }));
  expect(video.currentTime).toBe(4);
  expect(video.play).toHaveBeenCalledTimes(2);
});

it("keeps the active playlist clip and resumes both slots after a paused crossfade", () => {
  mobile = true;
  const { container } = render(
    <FullBleedVideoSection src="/single.mp4" mobilePlaylist={["/one.mp4", "/two.mp4"]} heading="Playlist" />,
  );
  act(enterViewport);
  const [outgoing, incoming] = container.querySelectorAll("video");
  Object.defineProperty(outgoing, "duration", { value: 4 });
  Object.defineProperty(incoming, "readyState", { value: 2 });
  outgoing.currentTime = 3.6;
  fireEvent.timeUpdate(outgoing);
  expect(incoming.style.opacity).toBe("1");
  incoming.currentTime = 0.25;
  fireEvent.click(screen.getByRole("button", { name: "Pause video" }));
  const pause = vi.mocked(HTMLMediaElement.prototype.pause);
  expect(pause.mock.contexts).toContain(outgoing);
  expect(pause.mock.contexts).toContain(incoming);
  const play = vi.mocked(HTMLMediaElement.prototype.play);
  play.mockClear();
  fireEvent.click(screen.getByRole("button", { name: "Play video" }));
  expect([...container.querySelectorAll("video")]).toEqual([outgoing, incoming]);
  expect(incoming.style.opacity).toBe("1");
  expect(incoming.currentTime).toBe(0.25);
  expect(play.mock.contexts).toContain(incoming);
  expect(play.mock.contexts).toContain(outgoing);
});

it("defers the next playlist download until the active clip nears its end", () => {
  mobile = true;
  const { container } = render(
    <FullBleedVideoSection src="/single.mp4" mobilePlaylist={["/one.mp4", "/two.mp4"]} heading="Playlist" />,
  );
  act(enterViewport);
  const [active, next] = container.querySelectorAll("video");
  expect(next.preload).toBe("none");
  Object.defineProperty(active, "duration", { value: 20 });
  active.currentTime = 10;
  fireEvent.timeUpdate(active);
  expect(next.preload).toBe("none");
  active.currentTime = 18;
  fireEvent.timeUpdate(active);
  expect(next.preload).toBe("auto");
});
