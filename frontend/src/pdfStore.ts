// The server assigns a new ID on every upload, even for identical filenames.
async function access<T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const open = indexedDB.open("folio-originals", 1)
    open.onupgradeneeded = () => open.result.createObjectStore("pdfs")
    open.onsuccess = () => resolve(open.result)
    open.onerror = () => reject(open.error)
  })
  try {
    return await new Promise<T>((resolve, reject) => {
      const tx = db.transaction("pdfs", mode)
      tx.onabort = () => reject(tx.error)
      const request = operation(tx.objectStore("pdfs"))
      tx.oncomplete = () => resolve(request.result)
    })
  } finally {
    db.close()
  }
}

export const savePdf = (id: string, file: File) =>
  access("readwrite", store => store.put(file.slice(0, file.size, "application/pdf"), id))
export const loadPdf = (id: string) => access<Blob | undefined>("readonly", store => store.get(id))
export const removePdf = (id: string) => access("readwrite", store => store.delete(id))
