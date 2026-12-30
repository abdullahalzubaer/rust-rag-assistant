import type { ComponentProps } from "react"

export function Textarea({ className = "", ...props }: ComponentProps<"textarea">) {
  return <textarea data-slot="textarea" className={`flex w-full resize-none bg-transparent text-base placeholder:text-muted-foreground disabled:opacity-50 ${className}`} {...props} />
}
