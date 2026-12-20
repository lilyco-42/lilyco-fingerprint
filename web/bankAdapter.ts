// The SDK's directory reader only needs join and readFile. Never enable remote cache writes.
export const join=(...parts:string[])=>parts.join("/")
export async function readFile(path:string){
 if(!["bank/unified_bank.json","bank/shared_detector.bin"].includes(path))throw Error("E_BANK_PATH")
 const response=await fetch(import.meta.env.BASE_URL+path)
 if(!response.ok)throw Error("E_BANK")
 return new Uint8Array(await response.arrayBuffer())
}
const unsupported=()=>{throw Error("E_NODE_ONLY")}
export {unsupported as stat,unsupported as mkdir,unsupported as rename,unsupported as rm,unsupported as utimes,unsupported as writeFile,unsupported as homedir,unsupported as dirname,unsupported as randomBytes,unsupported as stripVTControlCharacters}
