import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import AdminProductsPage from "@/app/imtheboss/products/page";

vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn().mockResolvedValue({}) }));
vi.mock("@/lib/admin-queries", async (original) => ({
  ...await original<typeof import("@/lib/admin-queries")>(),
  fetchCategories: vi.fn().mockResolvedValue([]), fetchProductsList: vi.fn().mockResolvedValue([]),
  fetchSizes: vi.fn().mockResolvedValue([]), fetchColors: vi.fn().mockResolvedValue([]),
  fetchFabrics: vi.fn().mockResolvedValue([]), fetchWeaves: vi.fn().mockResolvedValue([]),
  fetchOccasions: vi.fn().mockResolvedValue([]), searchProductMoods: vi.fn().mockResolvedValue([]),
}));

beforeEach(() => {
  sessionStorage.clear();
  let next = 0;
  URL.createObjectURL = vi.fn(() => `blob:photo-${++next}`);
  URL.revokeObjectURL = vi.fn();
});

const photo = (name: string) => new File([name], name, { type: "image/jpeg" });
const removeButtons = () => screen.queryAllByRole("button", { name: "Remove image" });

async function openForm() {
  const user = userEvent.setup();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const { container } = render(<QueryClientProvider client={client}><AdminProductsPage /></QueryClientProvider>);
  await user.click(screen.getByRole("button", { name: "Add product" }));
  const pick = async (...files: File[]) => {
    await user.upload(container.querySelector<HTMLInputElement>('input[type="file"]')!, files);
    return screen.findByRole("dialog", { name: "Review images" });
  };
  const finish = async (dialog: HTMLElement, button: "Confirm" | "Cancel") => {
    await user.click(within(dialog).getByRole("button", { name: button }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  };
  return { user, pick, finish };
}

it("lets the only confirmed photo be removed and picked again", async () => {
  const { user, pick, finish } = await openForm();
  const only = photo("one.jpg");
  await finish(await pick(only), "Confirm");
  expect(removeButtons()).toHaveLength(1);
  await user.click(removeButtons()[0]);
  expect(removeButtons()).toHaveLength(0);

  // The removed photo must be gone from the upload list too, not just hidden.
  await user.click(screen.getByRole("button", { name: "Next" }));
  expect(screen.getByText("At least one product image is required.")).toBeInTheDocument();
  await finish(await pick(only), "Confirm");
  expect(removeButtons()).toHaveLength(1);
});

it("adds later photos to the confirmed ones and drops only the new ones on Cancel", async () => {
  const { pick, finish } = await openForm();
  await finish(await pick(photo("one.jpg")), "Confirm");
  let review = await pick(photo("two.jpg"));
  await waitFor(() => expect(within(review).getAllByRole("button", { name: /Drag photo/ })).toHaveLength(2));
  expect([...review.querySelectorAll("img")].map((image) => image.getAttribute("src"))).toEqual(["blob:photo-1", "blob:photo-2"]);
  await finish(review, "Confirm");
  expect(removeButtons()).toHaveLength(2);

  review = await pick(photo("three.jpg"));
  await waitFor(() => expect(within(review).getAllByRole("button", { name: /Drag photo/ })).toHaveLength(3));
  await finish(review, "Cancel");
  expect(removeButtons()).toHaveLength(2);
});
