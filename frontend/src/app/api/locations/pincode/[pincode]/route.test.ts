import { GET } from "./route";

afterEach(() => vi.unstubAllGlobals());

it("rejects malformed pincodes before contacting the service", async () => {
  const fetchMock = vi.fn();
  vi.stubGlobal("fetch", fetchMock);
  const response = await GET(new Request("http://localhost"), { params: Promise.resolve({ pincode: "123" }) });
  expect(response.status).toBe(400);
  expect(fetchMock).not.toHaveBeenCalled();
});

it("returns unique location choices from postal offices", async () => {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => [{ Status: "Success", PostOffice: [
    { State: "Karnataka", District: "Bangalore" }, { State: "Karnataka", District: "Bangalore" },
  ] }] }));
  const response = await GET(new Request("http://localhost"), { params: Promise.resolve({ pincode: "560001" }) });
  expect(await response.json()).toEqual({ state: "Karnataka", city: "Bangalore", cities: ["Bangalore"] });
});

it("handles a missing pincode without failing the address form", async () => {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true, json: async () => [{ Status: "Error", PostOffice: null }] }));
  const response = await GET(new Request("http://localhost"), { params: Promise.resolve({ pincode: "999999" }) });
  expect(response.status).toBe(404);
});
