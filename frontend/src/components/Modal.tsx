import { useEffect, useRef, type ReactNode } from "react"
import { X } from "lucide-react"
import { Button } from "./ui/button"

export function Modal({ title, children, close }: { title: string; children: ReactNode; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => { dialog.current?.showModal() }, [])
  return <dialog ref={dialog} onCancel={close} aria-label={title} onClick={e => {
    if (e.target === dialog.current) close()
  }}>
    <div className="p-6">
      <div className="flex items-center justify-between mb-5">
        <h2 className="text-xl font-semibold">{title}</h2>
        <Button size="icon" variant="ghost" aria-label="Close dialog" onClick={close}><X size={19} /></Button>
      </div>
      {children}
    </div>
  </dialog>
}
