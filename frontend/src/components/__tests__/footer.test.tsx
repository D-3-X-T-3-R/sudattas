import { render, screen } from "@testing-library/react";
import { Footer } from "@/components/footer";

describe("Footer", () => {
  it("shows trust and policy links for launch content minimums", () => {
    render(<Footer />);

    expect(screen.getByRole("link", { name: /about sudatta's/i })).toHaveAttribute("href", "/about");
    expect(screen.getByRole("link", { name: /cancellation policy/i })).toHaveAttribute(
      "href",
      "/cancellation-policy"
    );
    expect(screen.getByRole("link", { name: /cod & prepaid guide/i })).toHaveAttribute(
      "href",
      "/payment-guide"
    );
    expect(screen.getByRole("link", { name: /size & fit guide/i })).toHaveAttribute(
      "href",
      "/size-fit-guide"
    );
  });
});
