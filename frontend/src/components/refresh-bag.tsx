"use client";

import { useEffect } from "react";
import { notifyCartChanged } from "@/lib/cart-events";

/** Placing an order empties the saved bag, so reload it to keep the header count right. */
export function RefreshBag() {
  useEffect(() => notifyCartChanged(), []);
  return null;
}
