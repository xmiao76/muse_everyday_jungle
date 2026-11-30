/// <reference types="vite/client" />
declare module '*?worker&inline' {
  const ctor: new () => Worker;
  export default ctor;
}
