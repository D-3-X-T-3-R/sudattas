"use client";
import { encodeOccasions, occasionValues, productOccasions } from "@/lib/product-occasions";
import { generateProductCode, previewProductSku, productCodeFromSku, MAX_PRODUCT_CODE_LENGTH, MAX_SKU_COST_PAISE } from "@/lib/product-sku";
/* eslint-disable max-lines */
/* eslint-disable max-lines-per-function */

import { AdminNumber } from "@/components/admin/admin-number";
import { useState, useEffect, useMemo, useRef } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { gqlAdmin } from "@/lib/graphqlAdmin";
import { useDebouncedValue } from "@/hooks/use-debounced-value";
import { uploadNewProductImages, uploadProductImage } from "@/domains/admin/products/upload-product-image";
import { adminProductFormSchema } from "@/lib/schemas";
import { isSareeCategory, normalizeCatalogLabel } from "@/lib/catalog-labels";
import {
  PRODUCT_FORM_SECTIONS, productSectionCompletion, variantProblem, productFieldTarget, productErrorTarget,
  type ProductFormSection,
} from "@/domains/admin/products/product-form-progress";
import {
  BACKEND_MAX_META_TITLE_LEN,
  BACKEND_MAX_META_DESCRIPTION_LEN,
} from "@/lib/validation-schemas";
import {
  fetchCategories,
  fetchProductsList,
  fetchProductById,
  fetchSizes,
  fetchColors,
  createColor,
  fetchFabrics,
  createFabric,
  createWeave,
  createOccasion,
  fetchWeaves,
  fetchOccasions,
  searchProductMoods,
  searchProductMoodMappingsByProduct,
  createProductMood,
  updateProductMood,
  deleteProductMood,
  archiveProduct,
  activateProduct,
  permanentlyDeleteProduct,
  moveProductImageToProduct,
  createProductVariant,
  updateProductVariant,
  deleteProductVariant,
  createProductMoodMapping,
  deleteProductMoodMapping,
  createInventoryItem,
  searchInventoryByVariantId,
  updateInventoryItem,
  type ProductListRow,
  type ProductListRowWithVariantStock,
  type ProductImageListItem,
  type CategoryRow,
  type SizeRow,
  type ColorRow,
  type ProductMoodRow,
  type FabricRow,
  type WeaveRow,
  type OccasionRow,
} from "@/lib/admin-queries";
import type { AdminProductVariantRow } from "@/lib/schemas";
import { Card, CardContent, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ProductsFiltersCard } from "@/domains/admin/products/components/products-filters-card";
import { ProductsGridCard } from "@/domains/admin/products/components/products-grid-card";
import { ProductPreviewDialog } from "@/domains/admin/products/components/product-preview-dialog";
import { ArchiveProductDialog } from "@/domains/admin/products/components/archive-product-dialog";
import { PermanentlyDeleteProductDialog } from "@/domains/admin/products/components/permanently-delete-product-dialog";
import { MoveImageDialog } from "@/domains/admin/products/components/move-image-dialog";
import { DeleteEntityDialog } from "@/components/admin/delete-entity-dialog";
import {
  ProductImagesDialogs,
  type AdminReorderableImage,
} from "@/domains/admin/products/components/product-images-dialogs";
import {
  ProductVariantsSection,
} from "@/domains/admin/products/components/product-variants-section";
import { ProductMoodsSection } from "@/domains/admin/products/components/product-moods-section";
import { ProductImagesSection } from "@/domains/admin/products/components/product-images-section";
import { ProductTaxonomySelect } from "@/domains/admin/products/components/product-taxonomy-select";
import { ProductFormPreview } from "@/domains/admin/products/components/product-form-preview";
import { adminCardTitleClass } from "@/components/admin/admin-cards";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { cn } from "@/lib/utils";
import { useToast } from "@/components/ui/toast";
import { Spinner } from "@/components/ui/loading";
import { ProductFormTabs } from "@/domains/admin/products/components/product-form-tabs";
import { Plus, RefreshCw, ArrowLeft } from "lucide-react";
import {
  MAX_MONEY_PAISE,
  formatInrDisplay,
  optionalRupeesInputToPaise,
  paiseToRupeesInput,
  rupeesInputToPaise,
} from "@/lib/money";
import { toRouteFailureUi } from "@/lib/route-state";
import { NativeSelect } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { SwitchRow } from "@/components/ui/switch";

type ProductFormState = {
  name: string;
  description: string;
  priceRupees: string;
  costPriceRupees: string;
  stockQuantity: string;
  categoryId: string;
  sku: string;
  productCode: string;
  slug: string;
  fabric: string;
  weave: string;
  occasion: string;
  hasBlousePiece: boolean;
  careInstructions: string;
  productStatusId: string;
  maxPerOrder: string;
  metaTitle: string;
  metaDescription: string;
};

const DRAFT_KEY = "sudattas_admin_product_draft";

type FormSection = ProductFormSection;

/** Derive a URL-safe slug from a product name (lowercase, hyphenated, no repeats). */
function slugify(name: string): string {
  return name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 100);
}

function defaultSeoTitle(name: string): string {
  const cleanName = name.trim();
  return cleanName ? `${cleanName} | Sudatta's Designer Boutique`.slice(0, BACKEND_MAX_META_TITLE_LEN) : "";
}

function defaultSeoDescription(name: string, description: string): string {
  return (description.trim() || (name.trim() ? `Buy ${name.trim()} online from Sudatta's.` : ""))
    .slice(0, BACKEND_MAX_META_DESCRIPTION_LEN);
}

/** Get first non-empty URL from an image (supports camelCase and snake_case from API). */
function getImageUrl(img: ProductImageListItem | undefined): string {
  if (!img) return "";
  const raw = img as Record<string, unknown>;
  const u =
    (img.url as string | undefined) ??
    (img.thumbnailUrl as string | undefined) ??
    (raw.thumbnail_url as string | undefined) ??
    (raw.url as string | undefined) ??
    "";
  return typeof u === "string" && u.trim() !== "" ? u : "";
}

/** URL with cache-buster so the browser doesn't show stale cached image content. Pass loadKey (e.g. from beginEdit) to force refetch when opening edit. */
function getImageUrlWithCacheBuster(
  img: ProductImageListItem | undefined,
  loadKey?: string
): string {
  const u = getImageUrl(img);
  if (!u) return "";
  const raw = img as Record<string, unknown>;
  const id =
    (img as ProductImageListItem & { image_id?: string }).imageId ??
    (raw.image_id as string) ??
    "";
  const v = loadKey ? `${id}-${loadKey}` : id;
  const sep = u.includes("?") ? "&" : "?";
  return `${u}${sep}v=${v}`;
}

/** Thumbnail URL with cache-buster so list card shows updated image after sync. */
function getProductThumbnailWithCacheBuster(p: ProductListRow): string | null {
  const images = p.images ?? [];
  for (let i = 0; i < images.length; i++) {
    const img = images[i];
    const u = getImageUrl(img);
    if (!u) continue;
    const sep = u.includes("?") ? "&" : "?";
    const id =
      (img as ProductImageListItem & { image_id?: string }).imageId ??
      (img as ProductImageListItem & { image_id?: string }).image_id ??
      "";
    return `${u}${sep}v=${id}`;
  }
  return null;
}

function getProductStatusLabel(statusId?: string | null): string {
  if (!statusId) return "N/A";
  if (statusId === "1") return "Draft";
  if (statusId === "2") return "Active";
  if (statusId === "3") return "Archived";
  return statusId;
}

export default function AdminProductsPage() {
  const queryClient = useQueryClient();
  const { showToast } = useToast();
  const {
    data: categories = [],
    isLoading: categoriesLoading,
    isError: categoriesError,
    error: categoriesErrorObj,
    refetch: refetchCategories,
  } = useQuery<CategoryRow[], Error>({
    queryKey: ["admin", "categories"],
    queryFn: fetchCategories,
  });

  const [searchName, setSearchName] = useState("");
  const [searchCategoryId, setSearchCategoryId] = useState("");
  const [searchMoodId, setSearchMoodId] = useState("");
  const [searchFabric, setSearchFabric] = useState("");
  const [searchWeave, setSearchWeave] = useState("");
  const [searchOccasion, setSearchOccasion] = useState("");
  const [searchProductStatusId, setSearchProductStatusId] = useState("");
  const [searchPriceMinRupees, setSearchPriceMinRupees] = useState("");
  const [searchPriceMaxRupees, setSearchPriceMaxRupees] = useState("");
  const [searchLimit, setSearchLimit] = useState("20");
  const [activeTab, setActiveTab] = useState<"view" | "add">("view");
  const pendingSearch = useMemo(() => {
    const next: {
      nameOrSku?: string;
      categoryId?: string;
      moodId?: string;
      fabric?: string;
      weave?: string;
      occasion?: string;
      limit?: string;
      productStatusId?: string;
      startingPricePaise?: string;
      endingPricePaise?: string;
    } = {};
    const trimmedName = searchName.trim();
    const trimmedLimit = searchLimit.trim();
    if (trimmedName) next.nameOrSku = trimmedName;
    if (searchCategoryId) next.categoryId = searchCategoryId;
    if (searchMoodId) next.moodId = searchMoodId;
    if (searchFabric) next.fabric = searchFabric;
    if (searchWeave) next.weave = searchWeave;
    if (searchOccasion) next.occasion = searchOccasion;
    if (searchProductStatusId) next.productStatusId = searchProductStatusId;
    const minPaise = optionalRupeesInputToPaise(searchPriceMinRupees);
    const maxPaise = optionalRupeesInputToPaise(searchPriceMaxRupees);
    if (typeof minPaise === "number" && minPaise >= 0) {
      next.startingPricePaise = String(Math.min(minPaise, MAX_MONEY_PAISE));
    }
    if (typeof maxPaise === "number" && maxPaise >= 0) {
      next.endingPricePaise = String(Math.min(maxPaise, MAX_MONEY_PAISE));
    }
    if (trimmedLimit) next.limit = trimmedLimit;
    return next;
  }, [searchName, searchLimit, searchCategoryId, searchMoodId, searchFabric, searchWeave,
    searchOccasion, searchProductStatusId, searchPriceMinRupees, searchPriceMaxRupees]);
  const appliedSearch = useDebouncedValue(pendingSearch);

  const {
    data: products = [],
    isLoading: productsLoading,
    isError: productsError,
    error: productsErrorObj,
    refetch: refetchProducts,
  } = useQuery<ProductListRow[], Error>({
    queryKey: ["admin", "products", appliedSearch],
    queryFn: () => fetchProductsList(appliedSearch),
    enabled: true,
  });

  const { data: sizes = [] } = useQuery<SizeRow[], Error>({
    queryKey: ["admin", "sizes"],
    queryFn: fetchSizes,
    enabled: activeTab === "add",
  });
  const { data: colors = [] } = useQuery<ColorRow[], Error>({
    queryKey: ["admin", "colors"],
    queryFn: fetchColors,
    enabled: activeTab === "add",
  });
  const { data: weaves = [] } = useQuery<WeaveRow[], Error>({
    queryKey: ["admin", "weaves"],
    queryFn: fetchWeaves,
  });
  const { data: occasions = [] } = useQuery<OccasionRow[], Error>({
    queryKey: ["admin", "occasions"],
    queryFn: fetchOccasions,
  });
  const { data: existingMoods = [] } = useQuery<ProductMoodRow[], Error>({
    queryKey: ["admin", "productMoods"],
    queryFn: () => searchProductMoods({}),
  });
  const createMoodMutation = useMutation({
    mutationFn: (name: string) => createProductMood(name),
    onSuccess: (created) => {
      if (created) {
        queryClient.invalidateQueries({ queryKey: ["admin", "productMoods"] });
        setSelectedMoodIds((prev) => (prev.includes(created.moodId) ? prev : [...prev, created.moodId]));
        setNewMoodName("");
        setMoodCreateError("");
      }
    },
    onError: (err: Error) => setMoodCreateError(err.message || "Failed to create mood"),
  });
  const updateMoodMutation = useMutation({
    mutationFn: ({ moodId, moodName }: { moodId: string; moodName: string }) =>
      updateProductMood(moodId, moodName),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["admin", "productMoods"] });
      setEditingMoodId(null);
      setEditingMoodName("");
      setMoodManageError("");
    },
    onError: (err: Error) => setMoodManageError(err.message || "Failed to rename mood."),
  });
  const deleteMoodMutation = useMutation({
    mutationFn: (moodId: string) => deleteProductMood(moodId),
    onSuccess: (_data, moodId) => {
      queryClient.invalidateQueries({ queryKey: ["admin", "productMoods"] });
      setSelectedMoodIds((prev) => prev.filter((id) => id !== moodId));
      setDeleteMoodConfirm(null);
      setDeleteMoodError("");
    },
    onError: (err: Error) => setDeleteMoodError(err.message || "Failed to delete mood."),
  });

  const { data: fabrics = [] } = useQuery<FabricRow[], Error>({
    queryKey: ["admin", "fabrics"],
    queryFn: fetchFabrics,
  });

  const [archiveConfirm, setArchiveConfirm] = useState<ProductListRow | null>(null);
  const [permanentDeleteConfirm, setPermanentDeleteConfirm] = useState<ProductListRow | null>(null);
  const [permanentDeleteError, setPermanentDeleteError] = useState("");
  const [selectedProduct, setSelectedProduct] = useState<ProductListRow | null>(null);

  const [editingProductId, setEditingProductId] = useState<string | null>(null);

  const [form, setForm] = useState<ProductFormState>({
    name: "",
    description: "",
    priceRupees: "",
    costPriceRupees: "",
    stockQuantity: "0",
    categoryId: categories[0]?.categoryId ?? "",
    sku: "",
    productCode: "",
    slug: "",
    fabric: "",
    weave: "",
    occasion: "",
    hasBlousePiece: true,
    careInstructions: "",
    productStatusId: "2",
    maxPerOrder: "",
    metaTitle: "",
    metaDescription: "",
  });
  const [variants, setVariants] = useState<AdminProductVariantRow[]>([]);
  const [codeGenerationError, setCodeGenerationError] = useState("");
  const [isRegeneratingCode, setIsRegeneratingCode] = useState(false);
  const [hasRefreshedSku, setHasRefreshedSku] = useState(false);
  const hasRegeneratedCode = Boolean(form.sku && form.productCode && form.productCode !== productCodeFromSku(form.sku));
  const shouldRegenerateSku = hasRegeneratedCode || Boolean(editingProductId && hasRefreshedSku);

  const regenerateIdentifiers = async () => {
    setIsRegeneratingCode(true);
    setCodeGenerationError("");
    try {
      const code = await generateProductCode(form.name, form.description);
      setForm(previous => previous.sku === form.sku && previous.name === form.name && previous.description === form.description
        ? { ...previous, productCode: code } : previous);
    } catch (error) {
      setCodeGenerationError(error instanceof Error ? error.message : "Could not regenerate the product code. Please try again.");
    } finally {
      setIsRegeneratingCode(false);
    }
  };

  useEffect(() => {
    // Saved identifiers only change through explicit regeneration.
    if (form.sku) { setCodeGenerationError(""); return; }
    let current = true;
    setCodeGenerationError("");
    setForm(previous => previous.productCode ? { ...previous, productCode: "" } : previous);
    if (!form.name.trim()) return;
    const timeout = window.setTimeout(async () => {
      try {
        const code = await generateProductCode(form.name, form.description);
        if (current) setForm(previous => ({ ...previous, productCode: code }));
      } catch (error) {
        if (current) setCodeGenerationError(error instanceof Error ? error.message : "Could not generate the product code. Please try editing the name again.");
      }
    }, 250);
    return () => { current = false; window.clearTimeout(timeout); };
  }, [form.name, form.description, form.sku]);
  const [selectedMoodIds, setSelectedMoodIds] = useState<string[]>([]);
  const [newMoodName, setNewMoodName] = useState("");
  const [moodCreateError, setMoodCreateError] = useState("");
  const [editingMoodId, setEditingMoodId] = useState<string | null>(null);
  const [editingMoodName, setEditingMoodName] = useState("");
  const [moodManageError, setMoodManageError] = useState("");
  const [deleteMoodConfirm, setDeleteMoodConfirm] = useState<ProductMoodRow | null>(null);
  const [deleteMoodError, setDeleteMoodError] = useState("");
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [activeSection, setActiveSection] = useState<FormSection>("photos");
  const lastStepOpenedAt = useRef(-Infinity);
  const productFormRef = useRef<HTMLFormElement>(null);
  const [focusRequest, setFocusRequest] = useState<{ selector: string } | null>(null);
  const [fieldErrors, setFieldErrors] = useState<Partial<Record<keyof ProductFormState, string>>>({});
  const [slugTouched, setSlugTouched] = useState(false);
  const [metaTitleTouched, setMetaTitleTouched] = useState(false);
  const [metaDescriptionTouched, setMetaDescriptionTouched] = useState(false);

  const [imageFiles, setImageFiles] = useState<File[]>([]);
  const [imagePreviews, setImagePreviews] = useState<string[]>([]);
  /** When editing, images already linked to the product (from list row). */
  const [existingProductImages, setExistingProductImages] = useState<ProductImageListItem[]>([]);
  const [imageError, setImageError] = useState("");
  const [imageMessage, setImageMessage] = useState("");
  useEffect(() => {
    if (!focusRequest) return;
    const frame = window.requestAnimationFrame(() => {
      const element = productFormRef.current?.querySelector<HTMLElement>(focusRequest.selector);
      element?.scrollIntoView?.({ behavior: "smooth", block: "center" });
      element?.focus({ preventScroll: true });
    });
    return () => window.cancelAnimationFrame(frame);
  }, [focusRequest]);
  function revealField(section: FormSection, selector: string) {
    setActiveSection(section);
    setFocusRequest({ selector: `[data-product-section="${section}"] :is(${selector})` });
  }
  function handleProductError(err: Error & { fieldErrors?: Record<string, string> | null }) {
    setError(err.message || "Failed to save product.");
    const target = productErrorTarget(err);
    if (!target) return;
    if (target.section === "photos") setImageError(target.message);
    if ("field" in target) setFieldErrors((prev) => ({ ...prev, [target.field]: target.message }));
    revealField(target.section, target.selector);
  }
  const [imageDialogOpen, setImageDialogOpen] = useState(false);
  const [moveImageTarget, setMoveImageTarget] = useState<ProductImageListItem | null>(null);
  const [moveImageError, setMoveImageError] = useState("");
  const moveImageMutation = useMutation({
    mutationFn: (targetProductId: string) => {
      if (!moveImageTarget?.imageId) throw new Error("No image selected.");
      return moveProductImageToProduct(moveImageTarget.imageId, targetProductId);
    },
    onSuccess: () => {
      const moved = moveImageTarget;
      setExistingProductImages((prev) =>
        prev.filter((im) => im.imageId !== moved?.imageId)
      );
      queryClient.invalidateQueries({ queryKey: ["admin", "products"] });
      setMoveImageTarget(null);
      setMoveImageError("");
      showToast({ title: "Product images", description: "Image moved to the other product." });
    },
    onError: (err: Error) => setMoveImageError(err.message || "Failed to move image."),
  });
  /** When editing, image IDs that were present when we opened edit (so we can delete removed ones on Update). */
  const [initialExistingImageIdsWhenEdit, setInitialExistingImageIdsWhenEdit] = useState<string[]>([]);
  const [initialVariantIdsWhenEdit, setInitialVariantIdsWhenEdit] = useState<string[]>([]);
  /** True while uploads/refetch run after Update product (loading overlay shown). */
  const [isUpdateReflecting, setIsUpdateReflecting] = useState(false);
  /** Reorder images dialog: combined list (existing + new) for drag reorder while editing. */
  const [reorderImagesOpen, setReorderImagesOpen] = useState(false);
  const [reorderableImages, setReorderableImages] = useState<AdminReorderableImage[]>([]);
  /** When editing, Review images dialog shows all images (existing + new); this is the combined list for that dialog. */
  const [reviewImagesList, setReviewImagesList] = useState<AdminReorderableImage[]>([]);
  /** When set, this is the confirmed order (existing + new interleaved). Used for display and sync so order matches Review. */
  const [orderedProductImages, setOrderedProductImages] = useState<AdminReorderableImage[] | null>(
    null
  );
  /** Key set when loading product for edit so image URLs get a fresh cache-buster and browser refetches. */
  const [productImagesLoadKey, setProductImagesLoadKey] = useState<string>("");
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  /** Photos kept so far, restored if the review of newly picked ones is cancelled. */
  const filesBeforePick = useRef<File[]>([]);

  // Load draft from sessionStorage on first mount (product fields only; variants/moods not persisted)
  useEffect(() => {
    if (typeof window === "undefined") return;
    try {
      const raw = window.sessionStorage.getItem(DRAFT_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw) as Partial<ProductFormState>;
      setForm((prev) => ({
        ...prev,
        ...parsed,
        sku: "",
        productCode: parsed.productCode ?? "",
        hasBlousePiece: parsed.hasBlousePiece ?? prev.hasBlousePiece,
      }));
    } catch {
      // ignore malformed drafts
    }
  }, []);

  useEffect(() => {
    if (categories.length > 0 && !form.categoryId) {
      setForm((prev) => ({ ...prev, categoryId: categories[0].categoryId }));
    }
  }, [categories, form.categoryId]);

  const uploadedNewPhotos = useRef(new WeakMap<File, string>());

  const createProductMutation = useMutation({
    mutationFn: async (payload: {
      name: string;
      description: string;
      pricePaise: number;
      costPricePaise: number;
      stockQuantity: string;
      categoryId: string;
      productCode?: string;
      slug?: string;
      fabric?: string;
      weave?: string;
      occasion?: string;
      hasBlousePiece?: boolean;
      careInstructions?: string;
      productStatusId?: string;
      maxPerOrder: number;
      metaTitle?: string;
      metaDescription?: string;
    }) => {
      const product: Record<string, unknown> = {
        name: payload.name,
        description: payload.description,
        pricePaise: String(payload.pricePaise),
        costPricePaise: String(payload.costPricePaise),
        stockQuantity: payload.stockQuantity,
        categoryId: payload.categoryId,
      };
      if (payload.productCode?.trim()) product.productCode = payload.productCode.trim().toUpperCase();
      if (payload.slug?.trim()) product.slug = payload.slug.trim();
      if (payload.fabric?.trim()) product.fabric = payload.fabric.trim();
      if (payload.weave?.trim()) product.weave = payload.weave.trim();
      if (payload.occasion !== undefined) product.occasion = payload.occasion;
      if (payload.hasBlousePiece !== undefined) product.hasBlousePiece = payload.hasBlousePiece;
      if (payload.careInstructions?.trim()) product.careInstructions = payload.careInstructions.trim();
      if (payload.productStatusId?.trim()) product.productStatusId = payload.productStatusId.trim();
      if (payload.maxPerOrder) product.maxPerOrder = payload.maxPerOrder;
      if (payload.metaTitle?.trim()) product.metaTitle = payload.metaTitle.trim();
      if (payload.metaDescription?.trim()) product.metaDescription = payload.metaDescription.trim();
      product.details = {
        variants: variants.map((variant) => ({
          sizeId: variant.sizeId.trim(),
          colorId: variant.colorId?.trim() || undefined,
          additionalPricePaise: variant.additionalPricePaise?.trim()
            ? String(rupeesInputToPaise(variant.additionalPricePaise.trim()))
            : undefined,
          quantityAvailable: variant.quantityAvailable.trim(),
          reorderLevel: variant.reorderLevel?.trim() || undefined,
        })),
        moodIds: selectedMoodIds.map((id) => id.trim()).filter(Boolean),
        imageKeys: await uploadNewProductImages(imageFiles, uploadedNewPhotos.current),
      };
      const data = await gqlAdmin<{ createProduct?: Array<{ productId: string; name: string; formatted?: string }> }>(
        `mutation CreateProduct($product: NewProduct!) {
          createProduct(product: $product) { productId name formatted }
        }`,
        { product }
      );
      const created = data?.createProduct?.[0];
      if (!created?.productId) throw new Error("The server did not return a product ID.");
      return created;
    },
    onSuccess: async (created) => {
      setActiveSection("photos");
      setMessage(`Created: ${created.name}${created.formatted ? ` (${formatInrDisplay(created.formatted)})` : ""}`);
      setVariants([]);
      setSelectedMoodIds([]);
      setImageFiles([]);
      setOrderedProductImages(null);
      uploadedNewPhotos.current = new WeakMap();
      setForm((prev) => ({
        ...prev,
        name: "",
        description: "",
        priceRupees: "",
        costPriceRupees: "",
        stockQuantity: "0",
        categoryId: prev.categoryId,
        sku: "",
        productCode: "",
        slug: "",
        fabric: "",
        weave: "",
        occasion: "",
        hasBlousePiece: true,
        careInstructions: "",
        productStatusId: "2",
        maxPerOrder: "",
        metaTitle: "",
        metaDescription: "",
      }));
      if (typeof window !== "undefined") {
        window.sessionStorage.removeItem(DRAFT_KEY);
      }
      await queryClient.invalidateQueries({ queryKey: ["admin", "products"] });
    },
    onError: handleProductError,
  });

  const updateProductMutation = useMutation({
    mutationFn: async (payload: {
      productId: string;
      name: string;
      description: string;
      pricePaise: number;
      costPricePaise: number;
      categoryId: string;
      productCode?: string;
      slug?: string;
      fabric?: string;
      weave?: string;
      occasion?: string;
      hasBlousePiece?: boolean;
      careInstructions?: string;
      productStatusId?: string;
      maxPerOrder: number;
      metaTitle?: string;
      metaDescription?: string;
      selectedMoodIds?: string[];
      variants?: AdminProductVariantRow[];
      initialVariantIdsWhenEdit?: string[];
      /** Current existing images (after user may have removed some); used to compute which to delete. */
      currentExistingImages?: ProductImageListItem[];
      /** Image IDs when edit was opened; images not in currentExistingImages will be deleted. */
      initialExistingImageIdsWhenEdit?: string[];
    }) => {
      const product: Record<string, unknown> = {
        productId: payload.productId,
        name: payload.name,
        description: payload.description,
        pricePaise: String(payload.pricePaise),
        costPricePaise: String(payload.costPricePaise),
        categoryId: payload.categoryId,
        maxPerOrder: payload.maxPerOrder,
      };
      if (payload.productCode?.trim()) product.productCode = payload.productCode.trim().toUpperCase();
      if (payload.slug?.trim()) product.slug = payload.slug.trim();
      if (payload.fabric?.trim()) product.fabric = payload.fabric.trim();
      if (payload.weave?.trim()) product.weave = payload.weave.trim();
      if (payload.occasion !== undefined) product.occasion = payload.occasion;
      if (payload.hasBlousePiece !== undefined) product.hasBlousePiece = payload.hasBlousePiece;
      if (payload.careInstructions?.trim()) product.careInstructions = payload.careInstructions.trim();
      if (payload.productStatusId?.trim()) product.productStatusId = payload.productStatusId.trim();
      if (payload.metaTitle?.trim()) product.metaTitle = payload.metaTitle.trim();
      if (payload.metaDescription?.trim()) product.metaDescription = payload.metaDescription.trim();

      const data = await gqlAdmin<{ updateProduct?: Array<{ productId: string; name: string; formatted?: string }> }>(
        `mutation UpdateProduct($product: ProductMutation!) {
          updateProduct(product: $product) { productId name formatted }
        }`,
        { product }
      );
      const updated = data?.updateProduct?.[0];
      if (!updated?.productId) return updated ? { ...updated, failures: [] } : null;

      // Collected instead of only console.error'd — a failure here used to be completely
      // invisible: the toast still said "Product updated" while the DB silently diverged from
      // what the form showed (e.g. a "kept" variant row failing to update in place). Surfaced
      // to the admin in onSuccess below.
      const failures: string[] = [];

      // Sync mood mappings to match selectedMoodIds
      const selected = new Set((payload.selectedMoodIds ?? []).map((id) => id?.trim()).filter(Boolean));
      const current = await searchProductMoodMappingsByProduct(updated.productId);
      const currentMoodIds = new Set(current.map((m) => m.moodId));

      for (const moodId of selected) {
        if (!currentMoodIds.has(moodId)) {
          try {
            await createProductMoodMapping(updated.productId, moodId);
          } catch (err) {
            console.error("Failed to add mood mapping:", err);
            failures.push("adding a mood tag");
          }
        }
      }
      for (const m of current) {
        if (!selected.has(m.moodId)) {
          try {
            await deleteProductMoodMapping(updated.productId, m.moodId);
          } catch (err) {
            console.error("Failed to remove mood mapping:", err);
            failures.push("removing a mood tag");
          }
        }
      }

      // Sync variants + inventory (persist stock edits and new variants on update)
      const incomingVariants = payload.variants ?? [];
      const keptVariantIds = new Set<string>();
      for (const v of incomingVariants) {
        const rowLabel = v.sizeId?.trim() ? `size id ${v.sizeId.trim()}` : "an unlabeled size row";
        try {
          const sizeId = v.sizeId?.trim() || undefined;
          const colorId = v.colorId?.trim() || undefined;
          // See the create path above: field holds rupees as typed, converted to paise here only.
          const additionalPricePaise = v.additionalPricePaise?.trim()
            ? String(rupeesInputToPaise(v.additionalPricePaise.trim()))
            : undefined;
          const quantityAvailable = (v.quantityAvailable?.trim() || "0").replace(/^$/, "0");
          const reorderLevel = v.reorderLevel?.trim() || undefined;

          let variantId = v.variantId?.trim() || "";
          if (!variantId) {
            const createdVariant = await createProductVariant({
              productId: updated.productId,
              sizeId,
              colorId,
              additionalPricePaise,
            });
            variantId = createdVariant?.variantId ?? "";
            if (!variantId) {
              failures.push(`creating a new variant (${rowLabel})`);
              continue;
            }
          } else {
            try {
              await updateProductVariant({
                variantId,
                productId: updated.productId,
                sizeId,
                colorId,
                // A colour that is left out stays as it is, so choosing none has to be said.
                clearColor: colorId ? undefined : true,
                additionalPricePaise,
              });
            } catch (err) {
              console.error("Failed to update existing variant:", err);
              failures.push(`updating existing variant #${variantId} (${rowLabel})`);
              // Still mark it "kept" — the row wasn't actually removed from the product, and
              // failing to do so would make the cleanup loop below delete it outright on top
              // of the update failure.
              keptVariantIds.add(variantId);
              continue;
            }
          }
          keptVariantIds.add(variantId);

          const inventoryRows = await searchInventoryByVariantId(variantId);
          if (inventoryRows.length > 0) {
            // Pieces may have sold since the form was opened, so an untouched number is not sent,
            // and a new one goes with the number the admin saw.
            const stockChanged =
              v.loadedQuantity === undefined || Number(quantityAvailable) !== Number(v.loadedQuantity);
            if (stockChanged || reorderLevel !== undefined) {
              await updateInventoryItem({
                inventoryId: inventoryRows[0].inventoryId,
                quantityAvailable: stockChanged ? quantityAvailable : undefined,
                expectedQuantityAvailable: stockChanged ? v.loadedQuantity : undefined,
                reorderLevel,
              });
            }
          } else {
            await createInventoryItem({
              variantId,
              quantityAvailable,
              reorderLevel,
            });
          }
        } catch (err) {
          console.error("Failed to sync variant/inventory:", err);
          const reason = err instanceof Error && err.message ? ` (${err.message})` : "";
          failures.push(`saving stock for ${rowLabel}${reason}`);
        }
      }
      // Delete variants removed from the edit form
      for (const oldVariantId of payload.initialVariantIdsWhenEdit ?? []) {
        if (!keptVariantIds.has(oldVariantId)) {
          try {
            await deleteProductVariant(oldVariantId);
          } catch (err) {
            console.error("Failed to delete removed variant:", err);
            failures.push(`removing old variant #${oldVariantId}`);
          }
        }
      }

      return { ...updated, failures };
    },
    onSuccess: async (updated) => {
      try {
        const successText = updated
          ? `Updated: ${updated.name}${updated.formatted ? ` (${formatInrDisplay(updated.formatted)})` : ""}`
          : "Product updated.";
        setMessage(successText);
        const syncFailures = updated?.failures ?? [];
        if (syncFailures.length > 0) {
          showToast({
            title: "Product updated, but incomplete",
            variant: "error",
            description: `Some changes did not save: ${syncFailures.join("; ")}. Reopen the product to check its current sizes/stock and try again.`,
          });
        }
        // Sync product images: update order for kept, bulk insert new, delete removed (1 row per image)
        setIsUpdateReflecting(true);
        const productId = updated?.productId;
        const hasExisting = existingProductImages.length > 0;
        const hasNew = imageFiles.length > 0;
        const hasOrdered = orderedProductImages != null && orderedProductImages.length > 0;
        if (productId && (hasOrdered || hasExisting || hasNew)) {
          try {
            let items: Array<{ imageId?: string; key?: string; url?: string }>;
            if (hasOrdered && orderedProductImages) {
              // Preserve confirmed order: upload new in order, then build items in same order
              const newKeys: string[] = [];
              for (let i = 0; i < orderedProductImages.length; i++) {
                const item = orderedProductImages[i];
                if (item.type !== "new") continue;
                const file = item.file;
                try {
                  newKeys.push(await uploadProductImage(file, productId, i));
                } catch (uploadErr) {
                  const reason =
                    uploadErr instanceof Error ? uploadErr.message : "upload failed";
                  throw new Error(
                    `Image "${file.name}" (${newKeys.length + 1} of the new images) failed to upload: ${reason}. Product images were not changed. Remove or replace this file and try again.`
                  );
                }
              }
              let newIndex = 0;
              items = orderedProductImages.map((item) =>
                item.type === "existing"
                  ? { imageId: item.image.imageId ?? undefined, key: undefined, url: undefined }
                  : { imageId: undefined, key: newKeys[newIndex++], url: undefined }
              );
            } else {
              // No confirmed order: existing first, then new
              const newKeys: string[] = [];
              for (let i = 0; i < imageFiles.length; i++) {
                const file = imageFiles[i];
                try {
                  newKeys.push(await uploadProductImage(file, productId, i));
                } catch (uploadErr) {
                  const reason =
                    uploadErr instanceof Error ? uploadErr.message : "upload failed";
                  throw new Error(
                    `Image "${file.name}" (${newKeys.length + 1} of ${imageFiles.length} new images) failed to upload: ${reason}. Product images were not changed. Remove or replace this file and try again.`
                  );
                }
              }
              const existingItems = existingProductImages.map((im) => ({
                imageId: im.imageId ?? undefined,
                key: undefined,
                url: undefined,
              }));
              const newItems = newKeys.map((key) => ({
                imageId: undefined,
                key,
                url: undefined,
              }));
              items = [...existingItems, ...newItems];
            }
            const syncResult = await gqlAdmin<{
              syncProductImages?: Array<{ imageId: string; productId: string; url?: string | null }>;
            }>(
              `mutation SyncProductImages($input: SyncProductImagesInput!) {
                syncProductImages(input: $input) { imageId productId url }
              }`,
              {
                input: {
                  productId,
                  items,
                },
              }
            );
            const updatedImages = syncResult.syncProductImages ?? [];
            const mappedImages: ProductImageListItem[] = updatedImages.map((im) => ({
              imageId: im.imageId,
              thumbnailUrl: im.url ?? null,
              url: im.url ?? null,
            }));
            if (productId) {
              setSelectedProduct((prev) =>
                prev?.productId === productId
                  ? { ...prev, images: mappedImages }
                  : prev
              );
              queryClient.setQueryData<ProductListRow[]>(
                ["admin", "products", appliedSearch],
                (old) => {
                  if (!old) return old;
                  return old.map((prod) =>
                    prod.productId === productId ? { ...prod, images: mappedImages } : prod
                  );
                }
              );
            }
          } catch (err) {
            const reason = err instanceof Error ? err.message : "Image update failed.";
            setError(`The product details were saved, but the photos could not be updated. ${reason}`);
          }
        }
        await queryClient.refetchQueries({ queryKey: ["admin", "products"] });
        if (productId) {
          const list = queryClient.getQueryData<ProductListRow[]>([
            "admin",
            "products",
            appliedSearch,
          ]);
          const fresh = list?.find((p) => p.productId === productId);
          if (fresh) setSelectedProduct(fresh);
        }
        setEditingProductId(null);
        setImageFiles([]);
        setExistingProductImages([]);
        setOrderedProductImages(null);
        setInitialExistingImageIdsWhenEdit([]);
        setInitialVariantIdsWhenEdit([]);
      } finally {
        setIsUpdateReflecting(false);
      }
    },
    onError: handleProductError,
  });

  const handleChange = (
    e: React.ChangeEvent<
      HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement
    >
  ) => {
    const { name, value, type } = e.target;
    const checked = (e.target as HTMLInputElement).checked;
    setFormField(name, value, type === "checkbox" ? checked : value);
  };

  const setFormField = (name: string, value: string, fieldValue: string | boolean = value) => {
    if (name === "slug") setSlugTouched(value.trim() !== "");
    if (name === "metaTitle") setMetaTitleTouched(value.trim() !== "");
    if (name === "metaDescription") setMetaDescriptionTouched(value.trim() !== "");
    setForm((prev) => {
      const next = { ...prev, [name]: fieldValue };
      if (name === "categoryId") {
        next.hasBlousePiece = isSareeCategory(categories.find((category) => category.categoryId === value)?.name);
      }
      if (name === "name" && !slugTouched) {
        next.slug = slugify(value);
      }
      // Autofill SEO title/description with the same defaults the storefront falls back to
      // when they're left blank — gives the admin real, editable text instead of a blank field
      // plus a placeholder. Stops following once the admin edits the SEO field itself.
      if (name === "name" && !metaTitleTouched) {
        next.metaTitle = defaultSeoTitle(value);
      }
      if ((name === "name" || name === "description") && !metaDescriptionTouched) {
        next.metaDescription = defaultSeoDescription(next.name, next.description);
      }
      // Draft persistence is only for an in-progress new product — while editing an existing
      // one, `next` is that product's own real data, and there's no successful-edit hook that
      // clears this key, so writing here would leave it sitting in sessionStorage and silently
      // resurface as the "Add product" form's contents next time that tab is opened.
      if (typeof window !== "undefined" && !editingProductId) {
        window.sessionStorage.setItem(DRAFT_KEY, JSON.stringify(next));
      }
      return next;
    });
    setFieldErrors((prev) => {
      if (!prev[name as keyof ProductFormState]) return prev;
      const next = { ...prev };
      delete next[name as keyof ProductFormState];
      return next;
    });
    setError("");
    setMessage("");
  };

  /** Checks the given steps in order and opens the first one with a problem. */
  const validateSections = (ids: FormSection[]): boolean => {
    setError("");
    setMessage("");
    setImageError("");
    setImageMessage("");
    const sections = PRODUCT_FORM_SECTIONS.filter((section) => ids.includes(section.id));
    const fields = sections.flatMap((section) => section.fields);
    const problems: Partial<Record<keyof ProductFormState, string>> = {};
    const parsed = adminProductFormSchema.safeParse(form);
    if (!parsed.success) {
      const flat = parsed.error.flatten().fieldErrors as Partial<Record<keyof ProductFormState, string[]>>;
      for (const field of fields) {
        const message = flat[field]?.[0];
        if (message) problems[field] = message;
      }
    }
    if (ids.includes("basics")) {
      const pricePaise = rupeesInputToPaise(form.priceRupees || "0");
      if (pricePaise <= 0) problems.priceRupees ??= "Price must be greater than 0.";
      if (pricePaise > MAX_MONEY_PAISE) problems.priceRupees ??= "Price exceeds supported maximum.";
      // The schema only reaches this rule once every other step is valid.
      if (!form.sku && rupeesInputToPaise(form.costPriceRupees || "0") > MAX_SKU_COST_PAISE) {
        problems.costPriceRupees ??= "A four-digit SKU cost code supports a cost price up to ₹99,990";
      }
      if (!categories.some((category) => category.categoryId === form.categoryId)) {
        problems.categoryId ??= "Please select an available category.";
      }
    }
    setFieldErrors((prev) => ({
      ...Object.fromEntries(Object.entries(prev).filter(([field]) => !(fields as string[]).includes(field))),
      ...problems,
    }));

    for (const section of sections) {
      if (section.id === "photos" && totalPhotos === 0 && (!editingProductId || initialExistingImageIdsWhenEdit.length > 0)) {
        revealField("photos", "[data-product-photo-picker]");
        setImageError("At least one product image is required.");
        return false;
      }
      const field = section.fields.find((key) => problems[key]);
      if (field) {
        const target = productFieldTarget(field)!;
        revealField(target.section, target.selector);
        return false;
      }
      const stockError = section.id === "stock" ? variantProblem(variants) ?? unavailableVariantProblem() : null;
      if (stockError) {
        setError(stockError.message);
        revealField("stock", stockError.selector);
        return false;
      }
    }
    return true;
  };

  const unavailableVariantProblem = () => {
    const size = variants.findIndex((variant) => !sizes.some((option) => option.sizeId === variant.sizeId)
      && !(editingProductId && variant.variantId && variant.sizeId === "0"));
    if (size >= 0) return { message: "Select an available size for this variant.", selector: `[aria-label="Variant ${size + 1} size"]` };
    const color = variants.findIndex((variant) => variant.colorId && !colors.some((option) => option.colorId === variant.colorId));
    if (color >= 0) return { message: "Select an available color for this variant.", selector: `[aria-label="Variant ${color + 1} color"]` };
    return null;
  };

  const stepIndex = PRODUCT_FORM_SECTIONS.findIndex((section) => section.id === activeSection);
  const hasNextStep = !editingProductId && stepIndex < PRODUCT_FORM_SECTIONS.length - 1;

  const goToStep = (index: number) => {
    const { id } = PRODUCT_FORM_SECTIONS[index];
    if (index === PRODUCT_FORM_SECTIONS.length - 1) lastStepOpenedAt.current = performance.now();
    setActiveSection(id);
    requestAnimationFrame(() => {
      const formElement = productFormRef.current;
      formElement?.scrollIntoView?.({ block: "start" });
      formElement?.querySelector<HTMLElement>(`[role="tab"][data-tab-id="${id}"]`)?.focus({ preventScroll: true });
    });
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (isRegeneratingCode) return;
    // While adding, the button (and Enter) moves through the steps until the last one.
    if (hasNextStep) {
      if (validateSections([activeSection])) goToStep(stepIndex + 1);
      return;
    }
    // "Next" becomes "Add product" in the same spot, so ignore the second tap of a double tap.
    if (!editingProductId && performance.now() - lastStepOpenedAt.current < 500) return;
    if (!validateSections(PRODUCT_FORM_SECTIONS.map((section) => section.id))) return;
    const {
      name,
      description,
      priceRupees,
      costPriceRupees,
      categoryId,
      productCode,
      slug,
      fabric,
      weave,
      occasion,
      hasBlousePiece,
      careInstructions,
      productStatusId,
      maxPerOrder,
      metaTitle,
      metaDescription,
    } = adminProductFormSchema.parse(form);
    const pricePaise = rupeesInputToPaise(priceRupees || "0");
    const costPricePaise = rupeesInputToPaise(costPriceRupees);
    if (editingProductId) {
      updateProductMutation.mutate({
        productId: editingProductId,
        name,
        description: description || "",
        pricePaise,
        costPricePaise,
        categoryId,
        productCode: !form.sku || shouldRegenerateSku ? productCode || undefined : undefined,
        slug: slug || undefined,
        fabric: normalizeCatalogLabel(fabric) || undefined,
        weave: normalizeCatalogLabel(weave) || undefined,
        occasion: encodeOccasions(occasionValues(occasion)),
        hasBlousePiece: isSareeCategory(categories.find((category) => category.categoryId === categoryId)?.name) ? hasBlousePiece : false,
        careInstructions: careInstructions || undefined,
        productStatusId: productStatusId || undefined,
        maxPerOrder: Number(maxPerOrder || 0), // 0 means no limit.
        metaTitle: metaTitle || undefined,
        metaDescription: metaDescription || undefined,
        selectedMoodIds,
        variants,
        initialVariantIdsWhenEdit,
        currentExistingImages: existingProductImages,
        initialExistingImageIdsWhenEdit,
      });
    } else {
      createProductMutation.mutate({
        name,
        description: description || "",
        pricePaise,
        costPricePaise,
        stockQuantity: form.stockQuantity ?? "0",
        categoryId,
        productCode: form.sku ? undefined : productCode || undefined,
        slug: slug || undefined,
        fabric: normalizeCatalogLabel(fabric) || undefined,
        weave: normalizeCatalogLabel(weave) || undefined,
        occasion: encodeOccasions(occasionValues(occasion)),
        hasBlousePiece: isSareeCategory(categories.find((category) => category.categoryId === categoryId)?.name) ? hasBlousePiece : false,
        careInstructions: careInstructions || undefined,
        productStatusId: productStatusId || undefined,
        maxPerOrder: Number(maxPerOrder || 0), // 0 means no limit.
        metaTitle: metaTitle || undefined,
        metaDescription: metaDescription || undefined,
      });
    }
  };

  useEffect(() => {
    if (error) showToast({ group: "admin-product", title: "Product needs attention", description: error, variant: "error" });
  }, [error, showToast]);

  // Keep feedback visible when the form is scrolled to its action bar.
  useEffect(() => {
    if (!message) return;
    showToast({ group: "admin-product", title: "Products", description: message, variant: "success" });
    const t = setTimeout(() => setMessage(""), 8000);
    return () => clearTimeout(t);
  }, [message, showToast]);

  useEffect(() => {
    if (!imageMessage) return;
    const t = setTimeout(() => setImageMessage(""), 4000);
    return () => clearTimeout(t);
  }, [imageMessage]);

  // Preserve each file's preview URL when its position changes.
  const photoPreviewUrls = useRef(new Map<File, string>());
  useEffect(() => {
    const current = photoPreviewUrls.current;
    const selected = new Set(imageFiles);
    for (const [file, url] of current) {
      if (!selected.has(file)) {
        URL.revokeObjectURL(url);
        current.delete(file);
      }
    }
    setImagePreviews(imageFiles.map((file) => {
      const existing = current.get(file);
      if (existing) return existing;
      const url = URL.createObjectURL(file);
      current.set(file, url);
      return url;
    }));
  }, [imageFiles]);

  useEffect(() => {
    const urls = photoPreviewUrls.current;
    return () => {
      urls.forEach((url) => URL.revokeObjectURL(url));
      urls.clear();
    };
  }, []);

  // When Review images is open, show every photo: the confirmed ones in order, then the new picks
  useEffect(() => {
    if (!imageDialogOpen) return;
    const kept: AdminReorderableImage[] = orderedProductImages
      ?? existingProductImages.map((image) => ({ type: "existing" as const, image }));
    const placed = new Set(kept.map((item) => item.type === "new" ? item.file : null));
    const added = imagePreviews
      .map((previewUrl, i) => ({ type: "new" as const, file: imageFiles[i], previewUrl }))
      .filter(({ file }) => file && !placed.has(file));
    setReviewImagesList([...kept, ...added]);
  }, [imageDialogOpen, existingProductImages, imagePreviews, imageFiles, orderedProductImages]);

  const categoriesErrorUi =
    categoriesError && categoriesErrorObj
      ? toRouteFailureUi("admin", categoriesErrorObj)
      : null;
  const productsErrorUi =
    productsError && productsErrorObj
      ? toRouteFailureUi("admin", productsErrorObj)
      : null;
  const categoryNameById = Object.fromEntries(categories.map((c) => [c.categoryId, c.name]));

  const handleSearchClear = () => {
    setSearchName("");
    setSearchCategoryId("");
    setSearchMoodId("");
    setSearchFabric("");
    setSearchWeave("");
    setSearchOccasion("");
    setSearchProductStatusId("");
    setSearchPriceMinRupees("");
    setSearchPriceMaxRupees("");
    setSearchLimit("20");
  };

  const archiveProductMutation = useMutation({
    mutationFn: (productId: string) => archiveProduct(productId),
    onSuccess: async () => {
      await queryClient.refetchQueries({ queryKey: ["admin", "products"] });
      const name = archiveConfirm?.name ?? "Product";
      setMessage(`${name} archived.`);
      setArchiveConfirm(null);
    },
    onError: (err: Error) => setError(err.message || "Failed to archive product."),
  });

  const handleArchiveConfirm = () => {
    if (!archiveConfirm) return;
    archiveProductMutation.mutate(archiveConfirm.productId);
  };

  // No confirmation dialog — reactivating a hidden product back to visible is the low-risk,
  // easily-reversible direction (archive is the one that needs a confirm step).
  const activateProductMutation = useMutation({
    mutationFn: (product: ProductListRow) => activateProduct(product.productId),
    onSuccess: async (_data, product) => {
      await queryClient.refetchQueries({ queryKey: ["admin", "products"] });
      setMessage(`${product.name} activated.`);
    },
    onError: (err: Error) => setError(err.message || "Failed to activate product."),
  });

  const permanentlyDeleteMutation = useMutation({
    mutationFn: (productId: string) => permanentlyDeleteProduct(productId),
    onSuccess: (result) => {
      void refetchProducts();
      setPermanentDeleteConfirm(null);
      setPermanentDeleteError("");
      const imageNote =
        result.imagesPurgeFailed !== "0"
          ? ` (${result.imagesPurgeFailed} image(s) could not be purged from storage. This only affects storage costs)`
          : "";
      setMessage(
        `${result.name} permanently deleted. ${result.variantsDeleted} variant(s) and ${result.imagesDeleted} image(s) removed${imageNote}.`
      );
    },
    onError: (err: Error) =>
      setPermanentDeleteError(err.message || "Failed to permanently delete product."),
  });

  const loadProductEditData = async (productId: string): Promise<string[]> => {
    try {
      const mappings = await searchProductMoodMappingsByProduct(productId);
      return mappings.map((m) => m.moodId);
    } catch (err) {
      console.error("Failed to load product moods for edit:", err);
      return [];
    }
  };

  const beginEditProduct = async (p: ProductListRow) => {
    setHasRefreshedSku(false);
    setActiveTab("add");
    setEditingProductId(p.productId);
    setError("");
    setFieldErrors({});
    setActiveSection("basics");
    // Opening an existing product should behave like creation: follow name edits
    // until the admin explicitly changes the slug in this editing session.
    setSlugTouched(false);
    setMetaTitleTouched(false);
    setMetaDescriptionTouched(false);
    setMessage(`Loading product…`);
    let product: ProductListRow = p;
    let moodIds: string[] = [];
    try {
      const [fresh, loadedMoodIds] = await Promise.all([
        fetchProductById(p.productId),
        loadProductEditData(p.productId),
      ]);
      if (fresh) product = fresh;
      moodIds = loadedMoodIds;
    } catch (err) {
      console.error("Failed to load product for edit:", err);
      setError("Failed to load product. Using list data.");
    }
    setForm((prev) => ({
      ...prev,
      name: product.name ?? "",
      description: product.description ?? "",
      priceRupees: paiseToRupeesInput(product.amountPaise),
      costPriceRupees: paiseToRupeesInput(product.costPricePaise),
      stockQuantity: product.stockQuantity ?? "",
      categoryId: product.categoryId ?? prev.categoryId ?? "",
      sku: product.sku ?? "",
      productCode: productCodeFromSku(product.sku),
      slug: slugify(product.name ?? ""),
      fabric: product.fabric ?? "",
      weave: product.weave ?? "",
      occasion: encodeOccasions(productOccasions(product)),
      hasBlousePiece: product.hasBlousePiece ?? true,
      careInstructions: product.careInstructions ?? "",
      productStatusId: product.productStatusId ?? "",
      maxPerOrder: product.maxPerOrder ? String(product.maxPerOrder) : "",
      metaTitle: defaultSeoTitle(product.name ?? ""),
      metaDescription: defaultSeoDescription(product.name ?? "", product.description ?? ""),
    }));
    const variantRows = (product as ProductListRowWithVariantStock).variantStock ?? [];
    setVariants(
      variantRows.map((v) => ({
        variantId: v.variantId,
        sizeId: v.sizeId ?? "",
        colorId: v.colorId ?? "",
        additionalPricePaise: paiseToRupeesInput(v.additionalPricePaise ?? "0"),
        quantityAvailable: String(v.quantity ?? 0),
        loadedQuantity: String(v.quantity ?? 0),
        reorderLevel: undefined,
      }))
    );
    setInitialVariantIdsWhenEdit(
      variantRows
        .map((v) => v.variantId)
        .filter((id): id is string => !!id)
    );
    setSelectedMoodIds(moodIds);
    setImageFiles([]);
    setImageError("");
    setImageMessage("");
    const images = product.images ?? [];
    setExistingProductImages(images);
    setOrderedProductImages(null);
    setProductImagesLoadKey(String(Date.now()));
    setInitialExistingImageIdsWhenEdit(
      images
        .map(
          (im) =>
            (im as ProductImageListItem & { image_id?: string }).imageId ??
            (im as ProductImageListItem & { image_id?: string }).image_id
        )
        .filter((id): id is string => !!id)
    );
    setMessage(`Editing product: ${product.name}`);
  };

  const totalPhotos = existingProductImages.length + imageFiles.length;
  const completion = productSectionCompletion(form, variants, totalPhotos, selectedMoodIds.length);

  const startNewProduct = () => {
    setActiveTab("add");
    setEditingProductId(null);
    // Full reset — this button is reachable mid-edit too (not just from the products
    // list), and previously only cleared a few auxiliary flags, leaving whatever
    // product's fields/images/variants/moods were currently loaded still on screen.
    setForm((prev) => ({
      ...prev,
      name: "",
      description: "",
      priceRupees: "",
      costPriceRupees: "",
      stockQuantity: "0",
      sku: "",
      productCode: "",
      slug: "",
      fabric: "",
      weave: "",
      occasion: "",
      hasBlousePiece: true,
      careInstructions: "",
      productStatusId: "2",
      maxPerOrder: "",
      metaTitle: "",
      metaDescription: "",
    }));
    setVariants([]);
    setSelectedMoodIds([]);
    setImageFiles([]);
    setExistingProductImages([]);
    setOrderedProductImages(null);
    setInitialExistingImageIdsWhenEdit([]);
    setInitialVariantIdsWhenEdit([]);
    setImageError("");
    setImageMessage("");
    setFieldErrors({});
    setActiveSection("photos");
    setSlugTouched(false);
    setMetaTitleTouched(false);
    setMetaDescriptionTouched(false);
    if (typeof window !== "undefined") {
      window.sessionStorage.removeItem(DRAFT_KEY);
    }
  };

  return (
    <AdminPageShell
      action={activeTab === "view" ? (
        <Button type="button" onClick={startNewProduct}><Plus />Add product</Button>
      ) : (
        <Button type="button" variant="outline" onClick={() => setActiveTab("view")}><ArrowLeft />View products</Button>
      )}
    >
      {activeTab === "view" && (
        <>
          <ProductsFiltersCard
            filters={{
              searchName,
              searchCategoryId,
              searchProductStatusId,
              searchMoodId,
              searchPriceMinRupees,
              searchPriceMaxRupees,
              searchLimit,
              searchFabric,
              searchWeave,
              searchOccasion,
            }}
            categories={categories.map((c) => ({ id: c.categoryId, name: c.name }))}
            moods={existingMoods.map((m) => ({ id: m.moodId, name: m.moodName }))}
            fabrics={fabrics.map((f) => ({ id: f.fabricId, name: f.fabricName }))}
            weaves={weaves.map((w) => ({ id: w.weaveId, name: w.weaveName }))}
            occasions={occasions.map((o) => ({ id: o.occasionId, name: o.occasionName }))}
            onFiltersChange={(next) => {
              setSearchName(next.searchName);
              setSearchCategoryId(next.searchCategoryId);
              setSearchProductStatusId(next.searchProductStatusId);
              setSearchMoodId(next.searchMoodId);
              setSearchPriceMinRupees(next.searchPriceMinRupees);
              setSearchPriceMaxRupees(next.searchPriceMaxRupees);
              setSearchLimit(next.searchLimit);
              setSearchFabric(next.searchFabric);
              setSearchWeave(next.searchWeave);
              setSearchOccasion(next.searchOccasion);
            }}
            onClear={handleSearchClear}
            onRefresh={() => {
              void refetchProducts();
            }}
          />
          <ProductsGridCard
            products={products}
            productsLoading={productsLoading}
            productsError={productsError}
            productsErrorUi={productsErrorUi}
            categoryNameById={categoryNameById}
            getThumbnail={getProductThumbnailWithCacheBuster}
            getProductStatusLabel={getProductStatusLabel}
            onRetry={() => {
              void refetchProducts();
            }}
            onOpenProduct={setSelectedProduct}
            onEditProduct={beginEditProduct}
            onArchiveProduct={setArchiveConfirm}
            onActivateProduct={(p) => activateProductMutation.mutate(p)}
            onPermanentlyDeleteProduct={(p) => {
              setPermanentDeleteError("");
              setPermanentDeleteConfirm(p);
            }}
          />

          <ArchiveProductDialog
            product={archiveConfirm}
            isPending={archiveProductMutation.isPending}
            onClose={() => setArchiveConfirm(null)}
            onConfirm={handleArchiveConfirm}
          />

          <PermanentlyDeleteProductDialog
            product={permanentDeleteConfirm}
            isPending={permanentlyDeleteMutation.isPending}
            error={permanentDeleteError}
            onClose={() => {
              setPermanentDeleteConfirm(null);
              setPermanentDeleteError("");
            }}
            onConfirm={() => {
              if (permanentDeleteConfirm) {
                permanentlyDeleteMutation.mutate(permanentDeleteConfirm.productId);
              }
            }}
          />

          <DeleteEntityDialog
            entity={deleteMoodConfirm ? { name: deleteMoodConfirm.moodName } : null}
            label="mood"
            isPending={deleteMoodMutation.isPending}
            error={deleteMoodError}
            warning="Products currently tagged with it will lose the tag."
            onClose={() => {
              setDeleteMoodConfirm(null);
              setDeleteMoodError("");
            }}
            onConfirm={() => {
              if (deleteMoodConfirm) deleteMoodMutation.mutate(deleteMoodConfirm.moodId);
            }}
          />

          <MoveImageDialog
            open={!!moveImageTarget}
            isPending={moveImageMutation.isPending}
            error={moveImageError}
            currentProductId={editingProductId}
            onClose={() => {
              setMoveImageTarget(null);
              setMoveImageError("");
            }}
            onConfirm={(targetProductId) => moveImageMutation.mutate(targetProductId)}
          />

          <ProductPreviewDialog
            key={selectedProduct?.productId ?? "preview-none"}
            product={selectedProduct}
            open={!!selectedProduct}
            onClose={() => setSelectedProduct(null)}
            categoryNameById={categoryNameById}
            getProductStatusLabel={getProductStatusLabel}
          />
        </>
      )}

      {activeTab === "add" && (
        <Card className="p-4 md:p-6">
          <CardTitle className={adminCardTitleClass}>
            {editingProductId ? "Edit product" : "Add new product"}
          </CardTitle>
          <CardContent className="relative mt-4">
            {isUpdateReflecting && (
              <div
                className="absolute inset-0 z-10 flex flex-col items-center justify-center gap-3 rounded-[var(--radius-panel)] bg-[var(--color-ivory)]/95"
                aria-live="polite"
                aria-busy="true"
              >
                <Spinner />
                <p className="text-sm font-medium text-[var(--color-ink)]">
                  Updating images &amp; refreshing…
                </p>
              </div>
            )}
            {categoriesError && (
              <div className="mb-4 rounded-lg border border-[var(--color-error)] bg-[var(--color-error)]/10 px-3 py-2 text-sm text-[var(--color-error)]">
                <p className="font-medium">Can&apos;t load categories.</p>
                <p className="mt-1 text-xs text-[var(--color-error)]/80">
                  {categoriesErrorUi?.message ?? "Please try again."}
                </p>
                <Button
                  type="button"
                  onClick={() => refetchCategories()}
                  variant="outline" size="sm" className="mt-2" data-destructive={true}
                >
                  Try again
                </Button>
              </div>
            )}
            {error && (
              <div data-error="true"
                id="admin-product-form-error"
                className="mb-4 rounded-lg border border-[var(--color-error)] bg-[var(--color-error)]/10 px-3 py-2 text-sm text-[var(--color-error)]"
                role="alert"
              >
                {error}
              </div>
            )}
            {message && (
              <div
                className="mb-4 rounded-lg border border-[var(--color-green)]/30 bg-[var(--color-green)]/10 px-3 py-2 text-sm text-[var(--color-green)]"
                role="status"
              >
                {message}
              </div>
            )}
            <form ref={productFormRef} noValidate onSubmit={handleSubmit}>
              <div className="lg:grid lg:grid-cols-[minmax(0,1fr)_320px] lg:items-start lg:gap-8">
                <div className="min-w-0 space-y-4">
                  <ProductFormTabs
                    active={activeSection}
                    onSelect={setActiveSection}
                    isComplete={(id) => completion[id]}
                    hasError={(id) =>
                      PRODUCT_FORM_SECTIONS.some((s) => s.id === id && s.fields.some((f) => Boolean(fieldErrors[f])))
                      || (id === "photos" && !!imageError)
                      || (id === "stock" && !!error && !!variantProblem(variants))
                    }
                  />

              <div data-product-section="basics" className={cn(activeSection === "basics" ? "block space-y-4" : "hidden")}>
              <div>
                <label htmlFor="admin-product-name" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">
                  Name *
                </label>
                <Input
                  id="admin-product-name"
                  type="text"
                  name="name"
                  value={form.name}
                  onChange={handleChange}
                  placeholder="e.g. Ivory Silk Saree"
                  className={cn(fieldErrors.name && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                  autoFocus
                  aria-invalid={Boolean(fieldErrors.name)}
                  aria-describedby={fieldErrors.name ? "admin-product-name-error" : undefined}
                />
                {fieldErrors.name ? (
                  <p data-error="true" id="admin-product-name-error" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">
                    {fieldErrors.name}
                  </p>
                ) : null}
              </div>
              <div>
                <label htmlFor="admin-product-description" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">
                  Description
                </label>
                <Textarea
                  id="admin-product-description"
                  name="description"
                  value={form.description}
                  onChange={handleChange}
                  placeholder="Short description"
                  rows={3}
                  className="resize-y"
                  aria-invalid={Boolean(error)}
                  aria-describedby={error ? "admin-product-form-error" : undefined}
                />
              </div>
              <div className="grid grid-cols-2 gap-4">
                <div>
                  <label htmlFor="admin-product-price" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">
                    Price (₹) *
                  </label>
                  <Input
                    id="admin-product-price"
                    type="text"
                    name="priceRupees"
                    value={form.priceRupees}
                    onChange={handleChange}
                    placeholder="e.g. 499.00"
                    className={cn(fieldErrors.priceRupees && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                    aria-invalid={Boolean(fieldErrors.priceRupees)}
                    aria-describedby={fieldErrors.priceRupees ? "admin-product-price-error" : undefined}
                  />
                  {fieldErrors.priceRupees ? (
                    <p data-error="true" id="admin-product-price-error" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">
                      {fieldErrors.priceRupees}
                    </p>
                  ) : null}
                </div>
                <div>
                  <label htmlFor="admin-product-cost-price" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">
                    Cost price (₹) *
                  </label>
                  <Input id="admin-product-cost-price" type="text" inputMode="decimal" name="costPriceRupees"
                    value={form.costPriceRupees} onChange={handleChange} placeholder="e.g. 550.00" required
                    className={cn(fieldErrors.costPriceRupees && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                    aria-invalid={Boolean(fieldErrors.costPriceRupees)}
                    aria-describedby={fieldErrors.costPriceRupees ? "admin-product-cost-price-error" : "admin-product-cost-price-help"} />
                  {fieldErrors.costPriceRupees ? <p data-error="true" id="admin-product-cost-price-error" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.costPriceRupees}</p> : null}
                  <p id="admin-product-cost-price-help" className="mt-1.5 text-xs text-[var(--color-muted)]">Internal manufacturing cost. Visible only to admins.</p>
                </div>
              </div>
              <div>
                <label htmlFor="admin-product-category" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">
                  Category *
                </label>
                <NativeSelect
                  id="admin-product-category"
                  name="categoryId"
                  value={form.categoryId}
                  onChange={handleChange}
                  className={cn(fieldErrors.categoryId && "border-[var(--color-error)]"
                  )}
                  disabled={categoriesLoading || categoriesError}
                  aria-invalid={Boolean(fieldErrors.categoryId)}
                  aria-describedby={fieldErrors.categoryId ? "admin-product-category-error" : undefined}
                >
                  <option value="">
                    {categoriesLoading ? "Loading categories…" : "Select category"}
                  </option>
                  {categories.map((c) => (
                    <option key={c.categoryId} value={c.categoryId}>
                      {c.name || `Category ${c.categoryId}`}
                    </option>
                  ))}
                </NativeSelect>
                {fieldErrors.categoryId ? (
                  <p data-error="true" id="admin-product-category-error" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">
                    {fieldErrors.categoryId}
                  </p>
                ) : null}
              </div>
              </div>

              <div data-product-section="details" className={cn(activeSection === "details" ? "block space-y-4" : "hidden")}>
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <div>
                  <>
                    <div className="mb-1.5 flex items-center justify-between gap-2">
                    <label htmlFor="admin-product-code" className="block text-sm font-medium text-[var(--color-ink)]">Product code {!editingProductId && <span aria-hidden="true">*</span>}</label>
                    {editingProductId && <Button type="button" variant="ghost" size="icon" aria-label="Regenerate product code" title="Regenerate product code" disabled={isRegeneratingCode || !form.name.trim() || updateProductMutation.isPending} onClick={regenerateIdentifiers}>
                      <RefreshCw aria-hidden="true" className={cn("h-4 w-4", isRegeneratingCode && "animate-spin")} />
                    </Button>}
                    </div>
                    <Input id="admin-product-code" type="text" name="productCode" value={form.productCode} onChange={handleChange}
                      disabled
                      maxLength={MAX_PRODUCT_CODE_LENGTH} placeholder={form.sku ? "Not available" : "Generated from name and description"} autoCapitalize="characters" spellCheck={false}
                      className={cn(fieldErrors.productCode && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                      aria-invalid={Boolean(fieldErrors.productCode)} aria-required={!editingProductId && !form.sku}
                      aria-describedby={fieldErrors.productCode ? "admin-product-code-error" : "admin-product-code-help"} />
                    {fieldErrors.productCode && <p data-error="true" id="admin-product-code-error" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.productCode}</p>}
                    <p id="admin-product-code-help" className="mt-1.5 text-xs text-[var(--color-muted)]">{hasRegeneratedCode ? "New code will also be included in the SKU when you click Update." : form.sku ? "Refresh to generate a new code from the name, description and current IST timestamp." : "Generated from the name initials and a six-character hash of the description and current IST timestamp."}</p>
                    {codeGenerationError && <p data-error="true" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{codeGenerationError}</p>}
                  </>
                  <div className="mb-1.5 mt-3 flex items-center justify-between gap-2">
                  <label htmlFor="admin-product-sku" className="block text-sm font-medium text-[var(--color-ink)]">{form.sku ? "SKU" : "Generated SKU"}</label>
                  {editingProductId && <Button type="button" variant="ghost" size="icon" aria-label="Regenerate SKU" title="Regenerate SKU using the current product code, category and cost" disabled={isRegeneratingCode || updateProductMutation.isPending || !previewProductSku(form.categoryId, form.costPriceRupees, form.productCode)} onClick={() => setHasRefreshedSku(true)}>
                    <RefreshCw aria-hidden="true" className="h-4 w-4" />
                  </Button>}
                  </div>
                  <Input id="admin-product-sku" type="text" readOnly disabled
                    value={(shouldRegenerateSku ? previewProductSku(form.categoryId, form.costPriceRupees, form.productCode) : form.sku || previewProductSku(form.categoryId, form.costPriceRupees, form.productCode)) || ""}
                    placeholder="Generated when category, cost and product code are available" />
                  <p className="mt-1.5 text-xs text-[var(--color-muted)]">{form.sku && !shouldRegenerateSku ? "Refresh to rebuild using the current product code, category and cost. Product code stays unchanged." : "Cost code rounds up to the next ten rupees. The exact cost is kept separately."}</p>
                </div>
                <div>
                  <label htmlFor="admin-product-slug" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">Slug</label>
                  <Input
                    id="admin-product-slug"
                    type="text"
                    name="slug"
                    value={form.slug}
                    onChange={handleChange}
                    placeholder="Auto-filled from the name"
                    className={cn(fieldErrors.slug && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                    aria-invalid={Boolean(fieldErrors.slug)}
                  />
                  {fieldErrors.slug ? (
                    <p data-error="true" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.slug}</p>
                  ) : (
                    <p className="mt-1.5 text-sm text-[var(--color-muted)]">Used in the product&apos;s web address.</p>
                  )}
                </div>
              </div>
              <div className="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-3">
                <ProductTaxonomySelect
                  field="fabric" value={form.fabric} options={fabrics.map((item) => item.fabricName)}
                  onChange={(value) => setFormField("fabric", value)}
                  onAdd={async (name) => {
                    const item = await createFabric(name);
                    if (!item) throw new Error("Could not add fabric.");
                    await queryClient.invalidateQueries({ queryKey: ["admin", "fabrics"] });
                    return item.fabricName;
                  }}
                />
                <ProductTaxonomySelect
                  field="weave" value={form.weave} options={weaves.map((item) => item.weaveName)}
                  onChange={(value) => setFormField("weave", value)}
                  onAdd={async (name) => {
                    const item = await createWeave(name);
                    if (!item) throw new Error("Could not add weave.");
                    await queryClient.invalidateQueries({ queryKey: ["admin", "weaves"] });
                    return item.weaveName;
                  }}
                />
                <ProductTaxonomySelect
                  field="occasion" multiple value={form.occasion} options={occasions.map((item) => item.occasionName)}
                  onChange={(value) => setFormField("occasion", value)}
                  onAdd={async (name) => {
                    const item = await createOccasion(name);
                    if (!item) throw new Error("Could not add occasion.");
                    await queryClient.invalidateQueries({ queryKey: ["admin", "occasions"] });
                    return item.occasionName;
                  }}
                />
              </div>
              {isSareeCategory(categories.find((category) => category.categoryId === form.categoryId)?.name) && <SwitchRow
                className="mt-4"
                label="Comes with a blouse piece"
                name="hasBlousePiece"
                checked={form.hasBlousePiece}
                onChange={handleChange}
              />}
              <div className="mt-4">
                <label htmlFor="admin-product-care-instructions" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">Care instructions <span aria-hidden="true">*</span></label>
                <NativeSelect
                  id="admin-product-care-instructions"
                  name="careInstructions"
                  value={form.careInstructions}
                  onChange={handleChange}
                  aria-required="true"
                  aria-invalid={Boolean(fieldErrors.careInstructions)}
                  aria-describedby={fieldErrors.careInstructions ? "admin-product-care-instructions-error" : undefined}
                  className={cn(fieldErrors.careInstructions && "border-[var(--color-error)]"
                  )}
                >
                  <option value="">Select care instructions</option>
                  <option value="Dry Wash Only">Dry Wash Only</option>
                  <option value="Hand Wash">Hand Wash</option>
                </NativeSelect>
                {fieldErrors.careInstructions && (
                  <p data-error="true" id="admin-product-care-instructions-error" role="alert" className="mt-1.5 text-sm text-[var(--color-error)]">{fieldErrors.careInstructions}</p>
                )}
              </div>
              <div className="mt-4">
                <label htmlFor="admin-product-status" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">Product status</label>
                <NativeSelect
                  id="admin-product-status"
                  name="productStatusId"
                  value={form.productStatusId}
                  onChange={handleChange}
                  className="max-w-xs"
                >
                  <option value="">Not set</option>
                  <option value="1">Draft</option>
                  <option value="2">Active</option>
                  <option value="3">Archived</option>
                </NativeSelect>
              </div>
              <div className="mt-4">
                <label htmlFor="admin-product-max-per-order" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">Maximum per order</label>
                <Input
                  id="admin-product-max-per-order"
                  type="text"
                  inputMode="numeric"
                  name="maxPerOrder"
                  value={form.maxPerOrder}
                  onChange={handleChange}
                  placeholder="No limit"
                  maxLength={4}
                  className={cn("max-w-xs", fieldErrors.maxPerOrder && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                  aria-invalid={Boolean(fieldErrors.maxPerOrder)}
                  aria-describedby="admin-product-max-per-order-help"
                />
                {fieldErrors.maxPerOrder ? (
                  <p data-error="true" id="admin-product-max-per-order-help" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.maxPerOrder}</p>
                ) : (
                  <p id="admin-product-max-per-order-help" className="mt-1.5 text-sm text-[var(--color-muted)]">The most one customer can buy in an order, counting every size and colour. Leave empty for no limit.</p>
                )}
              </div>
              <div className="mt-4">
                <label htmlFor="admin-product-meta-title" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">SEO title</label>
                <Input
                  id="admin-product-meta-title"
                  type="text"
                  name="metaTitle"
                  value={form.metaTitle}
                  onChange={handleChange}
                  placeholder="Optional: overrides the default page title"
                  maxLength={BACKEND_MAX_META_TITLE_LEN}
                  className={cn(fieldErrors.metaTitle && "border-[var(--color-error)] focus:ring-[var(--color-error)]")}
                  aria-invalid={Boolean(fieldErrors.metaTitle)}
                />
                {fieldErrors.metaTitle ? (
                  <p data-error="true" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.metaTitle}</p>
                ) : (
                  <p className="mt-1.5 text-sm text-[var(--color-muted)]">
                    <AdminNumber value={form.metaTitle.length} />/{BACKEND_MAX_META_TITLE_LEN}. Shown as the page title in search results. Auto-filled from the product name; edit freely, or clear to use the default.
                  </p>
                )}
              </div>
              <div className="mt-4">
                <label htmlFor="admin-product-meta-description" className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">SEO description</label>
                <Textarea
                  id="admin-product-meta-description"
                  name="metaDescription"
                  value={form.metaDescription}
                  onChange={handleChange}
                  placeholder="Optional: overrides the default meta description shown in search results"
                  maxLength={BACKEND_MAX_META_DESCRIPTION_LEN}
                  rows={2}
                  className={cn(
                    "resize-y",
                    fieldErrors.metaDescription && "border-[var(--color-error)]"
                  )}
                  aria-invalid={Boolean(fieldErrors.metaDescription)}
                />
                {fieldErrors.metaDescription ? (
                  <p data-error="true" className="mt-1.5 text-sm text-[var(--color-error)]" role="alert">{fieldErrors.metaDescription}</p>
                ) : (
                  <p className="mt-1.5 text-sm text-[var(--color-muted)]">
                    <AdminNumber value={form.metaDescription.length} />/{BACKEND_MAX_META_DESCRIPTION_LEN}. Auto-filled from the description; edit freely, or clear to use the default.
                  </p>
                )}
              </div>
              </div>

              <div data-product-section="stock" className={cn(activeSection === "stock" ? "block" : "hidden")}>
              <ProductVariantsSection
                categoryId={form.categoryId}
                onAddColor={async (name) => {
                  const created = await createColor(name);
                  if (!created) throw new Error("Could not add color.");
                  queryClient.setQueryData<ColorRow[]>(["admin", "colors"], (prev = []) => [...prev, created]);
                  return created;
                }}
                variants={variants}
                setVariants={setVariants}
                sizes={sizes}
                colors={colors}
              />
              </div>

              <div data-product-section="moods" className={cn(activeSection === "moods" ? "block" : "hidden")}>
              <ProductMoodsSection
                existingMoods={existingMoods}
                selectedMoodIds={selectedMoodIds}
                setSelectedMoodIds={setSelectedMoodIds}
                newMoodName={newMoodName}
                setNewMoodName={setNewMoodName}
                moodCreateError={moodCreateError}
                setMoodCreateError={setMoodCreateError}
                createMoodMutation={createMoodMutation}
                editingMoodId={editingMoodId}
                editingMoodName={editingMoodName}
                setEditingMoodName={setEditingMoodName}
                moodManageError={moodManageError}
                updateMoodMutation={updateMoodMutation}
                onBeginEditMood={(m) => {
                  setEditingMoodId(m.moodId);
                  setEditingMoodName(m.moodName);
                  setMoodManageError("");
                }}
                onCancelEditMood={() => {
                  setEditingMoodId(null);
                  setEditingMoodName("");
                  setMoodManageError("");
                }}
                onSaveEditMood={() => {
                  if (!editingMoodId) return;
                  const name = editingMoodName.trim();
                  if (!name) {
                    setMoodManageError("Mood name is required.");
                    return;
                  }
                  updateMoodMutation.mutate({ moodId: editingMoodId, moodName: name });
                }}
                onRequestDeleteMood={(m) => {
                  setDeleteMoodError("");
                  setDeleteMoodConfirm(m);
                }}
              />
              </div>

              <div data-product-section="photos" className={cn(activeSection === "photos" ? "block" : "hidden")}>
              <ProductImagesSection
                imageError={imageError}
                imageMessage={imageMessage}
                fileInputRef={fileInputRef}
                setOrderedProductImages={setOrderedProductImages}
                setImageFiles={setImageFiles}
                setImageError={setImageError}
                setImageMessage={setImageMessage}
                setImageDialogOpen={(open) => {
                  filesBeforePick.current = imageFiles;
                  setImageDialogOpen(open);
                }}
                editingProductId={editingProductId}
                orderedProductImages={orderedProductImages}
                existingProductImages={existingProductImages}
                imagePreviews={imagePreviews}
                imageFiles={imageFiles}
                setReorderableImages={setReorderableImages}
                setReorderImagesOpen={setReorderImagesOpen}
                productImagesLoadKey={productImagesLoadKey}
                getImageUrlWithCacheBuster={getImageUrlWithCacheBuster}
                setExistingProductImages={setExistingProductImages}
                onRequestMoveImage={(img) => {
                  setMoveImageError("");
                  setMoveImageTarget(img);
                }}
              />
              </div>
                </div>

                {/* On phones, adding a product shows the preview only as a final look on the last step. */}
                <div data-product-preview className={cn("mt-6 lg:mt-0 lg:sticky lg:top-8", hasNextStep && "max-lg:hidden")}>
                  <ProductFormPreview
                    mobileMode={editingProductId ? "collapsed" : "open"}
                    name={form.name}
                    priceRupees={form.priceRupees}
                    categoryName={categoryNameById[form.categoryId] ?? ""}
                    statusLabel={getProductStatusLabel(form.productStatusId)}
                    imageUrl={
                      imagePreviews[0] ||
                      getImageUrlWithCacheBuster(existingProductImages[0], productImagesLoadKey) ||
                      undefined
                    }
                  />
                </div>
              </div>

              <div className="sticky bottom-[calc(var(--admin-dock)_+_0.75rem)] z-10 mt-6 flex min-w-0 flex-wrap items-center gap-2 rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-white/95 p-3 shadow-[var(--shadow-soft)] backdrop-blur [&>button]:h-auto [&>button]:min-h-11 [&>button]:min-w-0 [&>button]:flex-1 [&>button]:whitespace-normal sm:[&>button]:flex-none">
                {!editingProductId && stepIndex > 0 && (
                  <Button type="button" variant="outline" disabled={createProductMutation.isPending} onClick={() => goToStep(stepIndex - 1)}>
                    Back
                  </Button>
                )}
                <Button
                  type="submit"
                  disabled={createProductMutation.isPending || updateProductMutation.isPending || isUpdateReflecting || isRegeneratingCode}
                >
                  {editingProductId
                    ? updateProductMutation.isPending || isUpdateReflecting
                      ? "Updating…"
                      : "Update"
                    : createProductMutation.isPending
                      ? "Creating…"
                      : hasNextStep ? "Next" : "Add product"}
                </Button>
                {editingProductId && (
                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => {
                      setEditingProductId(null);
                      setForm((prev) => ({
                        ...prev,
                        name: "",
                        description: "",
                        priceRupees: "",
                        costPriceRupees: "",
                        sku: "",
                        productCode: "",
                        slug: "",
                        fabric: "",
                        weave: "",
                        occasion: "",
                        hasBlousePiece: true,
                        careInstructions: "",
                        productStatusId: "2",
                        maxPerOrder: "",
                        metaTitle: "",
                        metaDescription: "",
                      }));
                      setVariants([]);
                      setSelectedMoodIds([]);
                      setImageFiles([]);
                      setExistingProductImages([]);
                      setOrderedProductImages(null);
                      setInitialExistingImageIdsWhenEdit([]);
                      setInitialVariantIdsWhenEdit([]);
                      setImageError("");
                      setImageMessage("");
                      setSlugTouched(false);
                      setMetaTitleTouched(false);
                      setMetaDescriptionTouched(false);
                      setFieldErrors({});
                      setActiveSection("basics");
                      setActiveTab("view");
                    }}
                  >
                    Cancel
                  </Button>
                )}
              </div>
            </form>
          </CardContent>
        </Card>
      )}
      <ProductImagesDialogs
        imageDialogOpen={imageDialogOpen}
        setImageDialogOpen={setImageDialogOpen}
        onCancelReview={() => {
          setImageDialogOpen(false);
          setImageFiles(filesBeforePick.current);
        }}
        reorderImagesOpen={reorderImagesOpen}
        setReorderImagesOpen={setReorderImagesOpen}
        existingProductImages={existingProductImages}
        imagePreviews={imagePreviews}
        imageFiles={imageFiles}
        reviewImagesList={reviewImagesList}
        setReviewImagesList={setReviewImagesList}
        setImageFiles={setImageFiles}
        setOrderedProductImages={setOrderedProductImages}
        setExistingProductImages={setExistingProductImages}
        reorderableImages={reorderableImages}
        setReorderableImages={setReorderableImages}
        productImagesLoadKey={productImagesLoadKey}
        getImageUrlWithCacheBuster={getImageUrlWithCacheBuster}
      />
    </AdminPageShell>
  );
}


