import { categorySizeOptions } from "./category-variants";

describe("database category sizing", () => {
  const sizes = [
    { sizeId: "free", sizeName: "Free Size", categoryId: null },
    { sizeId: "32", sizeName: "32", categoryId: "blouse" },
    { sizeId: "34", sizeName: "34", categoryId: "blouse" },
    { sizeId: "s", sizeName: "S", categoryId: "dress" },
  ];
  it("uses the category ID assignments rather than category names", () => {
    expect(categorySizeOptions("blouse", sizes).map((size) => size.sizeName)).toEqual(["32", "34"]);
    expect(categorySizeOptions("dress", sizes)).toEqual([sizes[3]]);
  });
  it("uses shared sizes when the category has none of its own", () => {
    expect(categorySizeOptions("saree", sizes)).toEqual([sizes[0]]);
    expect(categorySizeOptions("", sizes)).toEqual([sizes[0]]);
  });
  it("sorts numeric sizes without changing the source array", () => {
    const source = [
      { sizeId: "44", sizeName: "44", categoryId: "1" },
      { sizeId: "8", sizeName: "8", categoryId: "1" },
      { sizeId: "32", sizeName: "32", categoryId: "1" },
    ];
    expect(categorySizeOptions("1", source).map((size) => size.sizeName)).toEqual(["8", "32", "44"]);
    expect(source[0].sizeName).toBe("44");
  });
});
