import type { ComponentProps } from "react"

// A native-button adaptation of the shadcn/ui button, with Folio's palette.
const variants = {
  default: "bg-primary text-primary-foreground hover:opacity-90",
  ghost: "hover:bg-muted hover:text-foreground",
  outline: "border bg-background hover:bg-muted",
  accent: "bg-accent text-white hover:brightness-95",
}
const sizes = {
  default: "h-10 px-4 py-2",
  sm: "h-9 px-3",
  icon: "size-9 shrink-0",
}

type ButtonProps = ComponentProps<"button"> & {
  variant?: keyof typeof variants
  size?: keyof typeof sizes
}

export function Button({ className = "", variant = "default", size = "default", type = "button", ...props }: ButtonProps) {
  return <button type={type} data-slot="button" className={`inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-lg text-sm font-medium transition-colors disabled:pointer-events-none disabled:opacity-50 [&_svg]:shrink-0 ${variants[variant]} ${sizes[size]} ${className}`} {...props} />
}
