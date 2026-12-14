import {Search} from 'lucide-react';
export function SearchBar({value,onChange,placeholder='Search records...'}:{value:string;onChange:(value:string)=>void;placeholder?:string}){return <label className="searchbar"><Search size={15}/><input value={value} onChange={e=>onChange(e.target.value)} placeholder={placeholder}/></label>}
